//! Local decoding + seekable playback. No filesystem mutation and no network.
use cpal::traits::{DeviceTrait,HostTrait,StreamTrait};
use cpal::{FromSample,Sample,SampleFormat,SizedSample};
use std::{fs::File,path::Path,collections::VecDeque,time::{Duration,Instant},sync::{Arc,Mutex,atomic::{AtomicBool,AtomicU64,AtomicUsize,Ordering}}};
use symphonia::core::{audio::SampleBuffer,codecs::{DecoderOptions,CODEC_TYPE_NULL},errors::Error,formats::FormatOptions,io::MediaSourceStream,meta::MetadataOptions,probe::Hint};

#[derive(Debug)] pub struct Audio{pub samples:Vec<f32>,pub rate:u32,pub channels:usize,pub overview:Vec<f32>}
impl Audio{pub fn frames(&self)->usize{self.samples.len()/self.channels.max(1)}pub fn seconds(&self)->f64{self.frames() as f64/self.rate.max(1)as f64}}
fn finish(samples:Vec<f32>,rate:u32,channels:usize)->Result<Audio,String>{if channels==0||rate==0||samples.is_empty()||samples.len()%channels!=0{return Err("文件没有可播放的音频".into())}let frames=samples.len()/channels;let mut overview=vec![0.;120];for i in 0..120{let a=i*frames/120;let b=((i+1)*frames/120).max(a+1).min(frames);overview[i]=samples[a*channels..b*channels].iter().map(|v|v.abs()).fold(0.,f32::max);}Ok(Audio{samples,rate,channels,overview})}
pub fn decode(path:&Path)->Result<Audio,String>{
 let ext=path.extension().and_then(|x|x.to_str()).unwrap_or("");
 if ext.eq_ignore_ascii_case("wav"){let mut w=hound::WavReader::open(path).map_err(|e|e.to_string())?;let s=w.spec();let data:Vec<f32>=match s.sample_format{hound::SampleFormat::Float=>w.samples::<f32>().map(|x|x.map(|v|v.clamp(-1.,1.))).collect::<Result<_,_>>().map_err(|e|e.to_string())?,hound::SampleFormat::Int=>{let max=(1i64<<(s.bits_per_sample.min(32)-1))as f32;w.samples::<i32>().map(|x|x.map(|v|v as f32/max)).collect::<Result<_,_>>().map_err(|e|e.to_string())?}};return finish(data,s.sample_rate,s.channels as usize)}
 let source=Box::new(File::open(path).map_err(|e|e.to_string())?);let media=MediaSourceStream::new(source,Default::default());let mut hint=Hint::new();hint.with_extension(ext);
 let pro=symphonia::default::get_probe().format(&hint,media,&FormatOptions::default(),&MetadataOptions::default()).map_err(|e|e.to_string())?;let mut fmt=pro.format;
 let track=fmt.tracks().iter().find(|t|t.codec_params.codec!=CODEC_TYPE_NULL).ok_or("无法识别音轨")?;let tid=track.id;let mut decoder=symphonia::default::get_codecs().make(&track.codec_params,&DecoderOptions::default()).map_err(|e|e.to_string())?;let mut data=Vec::new();let mut rate=0;let mut ch=0;
 loop{let packet=match fmt.next_packet(){Ok(p)=>p,Err(Error::IoError(e))if e.kind()==std::io::ErrorKind::UnexpectedEof=>break,Err(e)=>return Err(e.to_string())};if packet.track_id()!=tid{continue}let decoded=decoder.decode(&packet).map_err(|e|e.to_string())?;let spec=*decoded.spec();rate=spec.rate;ch=spec.channels.count();let mut buf=SampleBuffer::<f32>::new(decoded.capacity()as u64,spec);buf.copy_interleaved_ref(decoded);data.extend_from_slice(buf.samples());}
 finish(data,rate,ch)
}
pub fn peak_height(v:f32)->f32{if !v.is_finite()||v<=0.0001{0.}else{((20.*v.abs().min(1.).log10()+60.)/60.).clamp(0.,1.)}}
pub fn smooth(previous:f32,target:f32)->f32{let n=previous+(target-previous)*if target>previous{0.78}else{0.40};if target==0.&&n<0.012{0.}else{n.clamp(0.,1.)}}

#[derive(Clone,Copy)] struct Segment{at:Instant,first:u64,n:u64,looping:bool}
#[derive(Default)] struct Clock{segments:VecDeque<Segment>,last:u64,real:bool}
impl Clock{
 fn audible(&mut self,now:Instant,rate:u32,total:u64)->u64{
  while self.segments.len()>1&&self.segments[1].at<=now{self.segments.pop_front();}
  if let Some(x)=self.segments.front(){if now>=x.at{let n=(now.duration_since(x.at).as_secs_f64()*rate as f64) as u64;let p=x.first+n.min(x.n);self.last=if x.looping{p%total.max(1)}else{p.min(total)};}}
  self.last
 }
 fn reset(&mut self,p:u64){self.segments.clear();self.last=p;}
}
pub const LIVE_BARS:usize=64;
pub fn live_bars(samples:&[i16],channels:usize)->[f32;LIVE_BARS]{
 let mut result=[0.;LIVE_BARS];let n=(samples.len()/channels.max(1)).min(512);if n<2{return result}
 // Fixed spectral coordinates; newest callback block only, no history or X motion.
 let mut re=[0f32;512];let mut im=[0f32;512];
 let start=samples.len()/channels-n;
 for i in 0..n{let j=(i as usize).reverse_bits()>>(usize::BITS-9);let a=(0..channels).map(|c|samples[(start+i)*channels+c]as f32/32768.).sum::<f32>()/channels as f32;re[j]=a*(0.5-0.5*(std::f32::consts::TAU*i as f32/(n-1)as f32).cos());}
 let mut width=2;while width<=512{for base in (0..512).step_by(width){for j in 0..width/2{let(wi,wr)=(-std::f32::consts::TAU*j as f32/width as f32).sin_cos();let a=base+j;let b=a+width/2;let tr=wr*re[b]-wi*im[b];let ti=wi*re[b]+wr*im[b];re[b]=re[a]-tr;im[b]=im[a]-ti;re[a]+=tr;im[a]+=ti;}}width*=2;}
 for(i,v)in result.iter_mut().enumerate(){let low=(256f32.powf(i as f32/LIVE_BARS as f32).floor()as usize).clamp(1,255);let high=(256f32.powf((i+1)as f32/LIVE_BARS as f32).ceil()as usize).clamp(low+1,256);let peak=(low..high).map(|j|(re[j]*re[j]+im[j]*im[j]).sqrt()*4./n as f32).fold(0.,f32::max);*v=peak_height(peak);}
 result
}
pub struct Engine{pub audio:Arc<Audio>,pub out_rate:u32,pub out_channels:usize,pub total:u64,pub pos:AtomicU64,pub paused:AtomicBool,pub ended:AtomicBool,pub peak:AtomicUsize,pub errors:AtomicUsize,epoch:AtomicU64,clock:Mutex<Clock>,pub repeat:AtomicBool}
impl Engine{
 pub fn new(audio:Arc<Audio>,out_rate:u32,out_channels:usize)->Arc<Self>{let total=((audio.frames()as u128*out_rate as u128+audio.rate as u128-1)/audio.rate as u128)as u64;Arc::new(Self{audio,out_rate,out_channels,total,pos:AtomicU64::new(0),paused:AtomicBool::new(true),ended:AtomicBool::new(false),peak:AtomicUsize::new(0),errors:AtomicUsize::new(0),epoch:AtomicU64::new(0),clock:Mutex::new(Clock::default()),repeat:AtomicBool::new(false)})}
 pub fn current(&self)->f64{let mut c=self.clock.lock().unwrap();let p=if c.real{c.audible(Instant::now(),self.out_rate,self.total)}else{self.pos.load(Ordering::Acquire)};p.min(self.total)as f64/self.out_rate as f64}
 pub fn set_repeat(&self,on:bool){self.repeat.store(on,Ordering::Release)}
 pub fn enable_real_clock(&self){self.clock.lock().unwrap().real=true;}
 pub fn duration(&self)->f64{self.audio.seconds()}
 pub fn seek(&self,seconds:f64){let frame=(seconds.max(0.)*self.out_rate as f64).round()as u64;let mut c=self.clock.lock().unwrap();c.reset(frame.min(self.total));self.epoch.fetch_add(1,Ordering::AcqRel);self.pos.store(frame.min(self.total),Ordering::Release);self.ended.store(frame>=self.total,Ordering::Release);if frame>=self.total{self.paused.store(true,Ordering::Release)}self.peak.store(0,Ordering::Release);}
 pub fn play(&self){if self.ended.load(Ordering::Acquire)||self.current()>=self.duration(){self.seek(0.);}self.paused.store(false,Ordering::Release);self.ended.store(false,Ordering::Release)}
 pub fn pause(&self){let mut c=self.clock.lock().unwrap();let p=if c.real{c.audible(Instant::now(),self.out_rate,self.total)}else{self.pos.load(Ordering::Acquire)};self.paused.store(true,Ordering::Release);self.epoch.fetch_add(1,Ordering::AcqRel);self.pos.store(p,Ordering::Release);c.reset(p);self.peak.store(0,Ordering::Release)}
 pub fn toggle(&self){if self.paused.load(Ordering::Acquire){self.play()}else{self.pause()}}
 fn sample(&self,frame:u64,out_ch:usize)->f32{let pos=frame as f64*self.audio.rate as f64/self.out_rate as f64;let i=(pos.floor()as usize).min(self.audio.frames().saturating_sub(1));let j=(i+1).min(self.audio.frames().saturating_sub(1));let f=(pos-i as f64)as f32;let get=|index:usize|{if self.out_channels==1&&self.audio.channels>1{let a=index*self.audio.channels;self.audio.samples[a..a+self.audio.channels].iter().sum::<f32>()/self.audio.channels as f32}else{self.audio.samples[index*self.audio.channels+out_ch.min(self.audio.channels-1)]}};get(i)*(1.-f)+get(j)*f}
 pub fn render<T:SizedSample+FromSample<f32>>(&self,out:&mut[T]){self.render_clocked(out,None)}
 pub fn render_clocked<T:SizedSample+FromSample<f32>>(&self,out:&mut[T],at:Option<Instant>){
 let mut c=self.clock.lock().unwrap();let old=self.pos.load(Ordering::Acquire);let repeat=self.repeat.load(Ordering::Acquire);if self.paused.load(Ordering::Acquire){for x in out{*x=T::from_sample(0.);}return}
 let mut pos=old;let mut n=0;let mut peak=0f32;
 for frame in out.chunks_mut(self.out_channels){if pos>=self.total&&repeat{pos=0;}if pos>=self.total{for x in frame{*x=T::from_sample(0.)}}else{for (ch,s) in frame.iter_mut().enumerate(){let v=self.sample(pos,ch).clamp(-1.,1.);peak=peak.max(v.abs());*s=T::from_sample(v)}pos+=1;n+=1;}}
 if repeat&&pos==self.total{pos=0;}self.pos.store(pos,Ordering::Release);self.peak.fetch_max((peak*32768.)as usize,Ordering::Relaxed);
 if let Some(at)=at{c.real=true;if n>0{c.segments.push_back(Segment{at,first:old,n,looping:repeat});}let audible=c.audible(Instant::now(),self.out_rate,self.total);if !repeat&&audible>=self.total{self.ended.store(true,Ordering::Release);self.paused.store(true,Ordering::Release);c.reset(self.total);}}
 else if !repeat&&pos>=self.total{self.ended.store(true,Ordering::Release);self.paused.store(true,Ordering::Release);}
 }

}
pub struct Playback{pub engine:Arc<Engine>,_stream:cpal::Stream}
impl Playback{
 fn build<T:SizedSample+FromSample<f32>+Send+'static>(d:&cpal::Device,cfg:&cpal::StreamConfig,e:Arc<Engine>)->Result<cpal::Stream,String>{let err=e.clone();d.build_output_stream(cfg,move|data:&mut[T],info|{let t=info.timestamp();let delay=t.playback.duration_since(&t.callback).unwrap_or(Duration::ZERO);e.render_clocked(data,Some(Instant::now()+delay))},move|_|{err.errors.fetch_add(1,Ordering::Relaxed);},None).map_err(|e|e.to_string())}
 pub fn open(audio:Arc<Audio>)->Result<Self,String>{let host=cpal::default_host();let d=host.default_output_device().ok_or("未找到输出设备")?;let cfg=d.default_output_config().map_err(|e|e.to_string())?;let f=cfg.sample_format();let c:cpal::StreamConfig=cfg.into();let e=Engine::new(audio,c.sample_rate.0,c.channels as usize);e.enable_real_clock();let s=match f{SampleFormat::F32=>Self::build::<f32>(&d,&c,e.clone()),SampleFormat::I16=>Self::build::<i16>(&d,&c,e.clone()),SampleFormat::I32=>Self::build::<i32>(&d,&c,e.clone()),SampleFormat::U16=>Self::build::<u16>(&d,&c,e.clone()),SampleFormat::U32=>Self::build::<u32>(&d,&c,e.clone()),SampleFormat::F64=>Self::build::<f64>(&d,&c,e.clone()),_=>Err(format!("不支持的输出格式 {:?}",f))}?;s.play().map_err(|e|e.to_string())?;Ok(Self{engine:e,_stream:s})}
}

#[cfg(test)] mod test{use super::*;
 #[test]fn quiet_speech_loud(){assert_eq!(peak_height(0.),0.);assert!(peak_height(0.002)<peak_height(0.06));assert!(peak_height(0.06)<peak_height(0.8));assert_eq!(peak_height(1.),1.);let mut a=1.;for _ in 0..30{a=smooth(a,0.)}assert_eq!(a,0.);}
 #[test]fn internal_play_seek_pause_repeat(){let a=Arc::new(finish((0..48000).map(|i|((i as f32*0.031).sin())*0.5).collect(),48000,1).unwrap());let e=Engine::new(a,44100,2);let mut b=vec![0f32;882];e.render(&mut b);assert!(b.iter().all(|x|*x==0.));e.play();e.render(&mut b);assert!(b.iter().any(|x|x.abs()>0.1));assert!((e.current()-0.01).abs()<0.001);e.pause();let p=e.current();e.render(&mut b);assert_eq!(p,e.current());assert!(b.iter().all(|v|*v==0.));e.seek(0.5);assert!((e.current()-0.5).abs()<0.001);e.play();e.render(&mut b);assert!(e.current()>0.5);e.seek(1.);assert!(e.ended.load(Ordering::Acquire));e.play();assert_eq!(e.current(),0.);e.render(&mut b);assert!(e.current()>0.);}
}
pub fn duration_hint(path:&Path)->Option<f64>{let ext=path.extension()?.to_str()?;if ext.eq_ignore_ascii_case("wav"){let w=hound::WavReader::open(path).ok()?;return Some(w.duration()as f64/w.spec().sample_rate as f64)}let source=Box::new(File::open(path).ok()?);let media=MediaSourceStream::new(source,Default::default());let mut h=Hint::new();h.with_extension(ext);let p=symphonia::default::get_probe().format(&h,media,&FormatOptions::default(),&MetadataOptions::default()).ok()?;let t=p.format.tracks().iter().find(|t|t.codec_params.codec!=CODEC_TYPE_NULL)?;let n=t.codec_params.n_frames?;Some(n as f64/t.codec_params.sample_rate? as f64)}


#[cfg(test)] mod v4_tests{use super::*;
 #[test] fn fixed_live_spectral_positions(){let a:Vec<i16>=(0..512).map(|i|((i as f32*std::f32::consts::TAU*20./512.).sin()*10000.)as i16).collect();let b:Vec<i16>=a.iter().map(|v|v/4).collect();let x=live_bars(&a,1);let y=live_bars(&b,1);let ix=x.iter().enumerate().max_by(|a,b|a.1.total_cmp(b.1)).unwrap().0;let iy=y.iter().enumerate().max_by(|a,b|a.1.total_cmp(b.1)).unwrap().0;assert_eq!(ix,iy);assert!(x[ix]>y[iy]);assert_eq!(live_bars(&[0;512],1),[0.;LIVE_BARS]);}
 #[test] fn fixed_overview_bins(){let a=finish((0..12000).map(|i|if i<3000||i>=9000{0.}else if i<6000{0.1}else{0.8}).collect(),12000,1).unwrap();assert_eq!(a.overview[..30],[0.;30]);assert_eq!(a.overview[30..60],[0.1;30]);assert_eq!(a.overview[60..90],[0.8;30]);assert_eq!(a.overview[90..],[0.;30]);}
 #[test] fn gapless_repeat(){let a=Arc::new(finish(vec![0.2;100],100,1).unwrap());let e=Engine::new(a,100,1);e.set_repeat(true);e.seek(0.9);e.play();let mut b=[0.;30];e.render(&mut b);assert!(b.iter().all(|x|(*x-0.2f32).abs()<1e-5));assert!((e.current()-0.20).abs()<1e-5);assert!(!e.ended.load(Ordering::Acquire));}
 #[test] fn latency_and_loop_clock(){let t=Instant::now();let mut c=Clock::default();c.segments.push_back(Segment{at:t+Duration::from_millis(50),first:900,n:300,looping:true});c.last=900;assert_eq!(c.audible(t,1000,1000),900);assert_eq!(c.audible(t+Duration::from_millis(100),1000,1000),950);assert_eq!(c.audible(t+Duration::from_millis(250),1000,1000),100);c.reset(300);assert_eq!(c.audible(t+Duration::from_secs(3),1000,1000),300);}
}
