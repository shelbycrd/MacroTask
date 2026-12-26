#![no_std]
#![no_main]
#![allow(non_snake_case)]
#![cfg_attr(not(all(target_os = "windows", target_arch = "x86_64")), allow(dead_code))]
#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
compile_error!("MacroTask currently targets x86_64-pc-windows-msvc.");

use core::{mem::size_of, panic::PanicInfo, ptr::{null, null_mut, addr_of, addr_of_mut, read, write}};

type H = isize;
type W = usize;
type L = isize;
type Hook = unsafe extern "system" fn(i32,W,L)->L;
type Proc = unsafe extern "system" fn(H,u32,W,L)->L;
#[repr(C)] #[derive(Clone,Copy)] struct Point { x:i32,y:i32 }
#[repr(C)] struct Rect { left:i32,top:i32,right:i32,bottom:i32 }
#[repr(C)] struct Msg { hwnd:H, message:u32, w:W, l:L, time:u32, pt:Point, private:u32 }
#[repr(C)] struct WndClass { style:u32, proc:Option<Proc>, cls_extra:i32, wnd_extra:i32, inst:H, icon:H, cursor:H, bg:H, menu:*const u16, class:*const u16 }
#[repr(C)] struct KeyboardHook { vk:u32, scan:u32, flags:u32, time:u32, extra:usize }
#[repr(C)] struct MouseHook { pt:Point, data:u32, flags:u32, time:u32, extra:usize }
#[repr(C)] #[derive(Clone,Copy)] struct KeyInput { vk:u16, scan:u16, flags:u32, time:u32, extra:usize }
#[repr(C)] #[derive(Clone,Copy)] struct MouseInput { dx:i32,dy:i32,data:u32,flags:u32,time:u32,extra:usize }
#[repr(C)] union InputData { key:KeyInput, mouse:MouseInput }
#[repr(C)] struct Input { kind:u32, data:InputData }
#[repr(C)] struct OpenFile {
 size:u32, owner:H, instance:H, filter:*const u16, custom:*mut u16, max_custom:u32,
 filter_index:u32, file:*mut u16, max_file:u32, title_file:*mut u16, max_title:u32,
 initial_dir:*const u16, title:*const u16, flags:u32, file_offset:u16, extension:u16,
 default_ext:*const u16, custom_data:L, hook:usize, template:*const u16,
 reserved:*mut u8, reserved2:u32, flags_ex:u32
}

#[link(name="user32")]
extern "system" {
 fn RegisterClassW(c:*const WndClass)->u16;
 fn CreateWindowExW(ex:u32,class:*const u16,name:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:H,menu:H,inst:H,param:*mut u8)->H;
 fn AdjustWindowRectEx(r:*mut Rect,style:u32,menu:i32,ex:u32)->i32;
 fn DefWindowProcW(h:H,m:u32,w:W,l:L)->L;
 fn ShowWindow(h:H,cmd:i32)->i32;
 fn UpdateWindow(h:H)->i32;
 fn DestroyWindow(h:H)->i32;
 fn LoadCursorW(inst:H,name:*const u16)->H;
 fn LoadIconW(inst:H,name:*const u16)->H;
 fn PeekMessageW(m:*mut Msg,h:H,min:u32,max:u32,flags:u32)->i32;
 fn TranslateMessage(m:*const Msg)->i32;
 fn DispatchMessageW(m:*const Msg)->L;
 fn PostQuitMessage(code:i32);
 fn PostMessageW(h:H,m:u32,w:W,l:L)->i32;
 fn MsgWaitForMultipleObjectsEx(n:u32,handles:*const H,ms:u32,mask:u32,flags:u32)->u32;
 fn SetWindowsHookExW(id:i32,cb:Option<Hook>,module:H,tid:u32)->H;
 fn UnhookWindowsHookEx(h:H)->i32;
 fn CallNextHookEx(h:H,c:i32,w:W,l:L)->L;
 fn RegisterHotKey(h:H,id:i32,mods:u32,vk:u32)->i32;
 fn UnregisterHotKey(h:H,id:i32)->i32;
 fn GetForegroundWindow()->H;
 fn SetForegroundWindow(h:H)->i32;
 fn WindowFromPoint(p:Point)->H;
 fn GetAncestor(h:H,flag:u32)->H;
 fn IsWindow(h:H)->i32;
 fn SetCursorPos(x:i32,y:i32)->i32;
 fn SetWindowPos(h:H,after:H,x:i32,y:i32,cx:i32,cy:i32,flags:u32)->i32;
 fn SendInput(n:u32,input:*const Input,size:i32)->u32;
 fn SetWindowTextW(h:H,text:*const u16)->i32;
 fn EnableWindow(h:H,enabled:i32)->i32;
 fn SendMessageW(h:H,msg:u32,w:W,l:L)->L;
 fn MessageBoxW(h:H,text:*const u16,caption:*const u16,flags:u32)->i32;
}
#[link(name="kernel32")]
extern "system" {
 fn GetModuleHandleW(name:*const u16)->H;
 fn QueryPerformanceCounter(v:*mut i64)->i32;
 fn QueryPerformanceFrequency(v:*mut i64)->i32;
 fn ExitProcess(code:u32)->!;
 fn CreateFileW(name:*const u16,access:u32,share:u32,sec:*mut u8,creation:u32,attrs:u32,template:H)->H;
 fn ReadFile(h:H,buf:*mut u8,len:u32,n:*mut u32,over:*mut u8)->i32;
 fn WriteFile(h:H,buf:*const u8,len:u32,n:*mut u32,over:*mut u8)->i32;
 fn CloseHandle(h:H)->i32;
}
#[link(name="gdi32")] extern "system" { fn GetStockObject(id:i32)->H; }
#[link(name="comdlg32")] extern "system" {
 fn GetOpenFileNameW(f:*mut OpenFile)->i32;
 fn GetSaveFileNameW(f:*mut OpenFile)->i32;
 fn CommDlgExtendedError()->u32;
}
#[link(name="winmm")] extern "system" { fn timeBeginPeriod(ms:u32)->u32; fn timeEndPeriod(ms:u32)->u32; }

const fn wide<const N:usize>(s:&[u8])->[u16;N] {
 let mut result=[0u16;N]; let mut i=0;
 while i<s.len(){result[i]=s[i] as u16;i+=1;} result
}
macro_rules! w { ($s:literal)=>{{ static TEXT:[u16; $s.len()+1]=wide::<{$s.len()+1}>($s.as_bytes()); TEXT.as_ptr() }}; }
const MAX:usize=100_000;
const MAX_MS:u32=86_400_000;
const EMPTY:Event=Event{t:0,kind:0,a:0,b:0,c:0};
#[repr(C)] #[derive(Clone,Copy)] struct Event { t:u32,kind:u32,a:i32,b:i32,c:u32 }
const _: [();20]=[();size_of::<Event>()];
const _: [();40]=[();size_of::<Input>()];
const _: [();152]=[();size_of::<OpenFile>()];
static mut EVENTS:[Event;MAX]=[EMPTY;MAX];
static mut LOADING:[Event;MAX]=[EMPTY;MAX];
static mut PATH:[u16;1024]=[0;1024];
static mut COUNT:usize=0;
static mut MODE:u8=0; // 0 idle, 1 recording, 2 playback
static mut MAIN:H=0;
static mut INST:H=0;
static mut PREV:H=0;
static mut KEY_HOOK:H=0;
static mut MOUSE_HOOK:H=0;
static mut REC:H=0; static mut PLAY:H=0; static mut STOP:H=0; static mut OPEN:H=0; static mut SAVE:H=0;
static mut SPEED_BTN:H=0; static mut LOOP_BTN:H=0; static mut PIN_BTN:H=0; static mut STATUS:H=0;
static mut FREQ:i64=1;
static mut START:u64=0;
static mut INDEX:usize=0;
static mut SPEED:u32=100;
static mut REPEAT:u32=1; // zero means continuous playback
static mut REMAINING:u32=0;
static mut PINNED:bool=true;
static mut DIALOG:bool=false;
static mut LIMIT_POSTED:bool=false;
static mut TIMER:bool=false;
static mut KEYS:[u32;256]=[0;256];
static mut BUTTONS:u32=0;
static mut FINAL_DELAY:bool=false;
static mut HOTKEYS:bool=false; static mut STOP_HOTKEY:bool=false;

unsafe fn now()->u64 {
 let mut q=0; QueryPerformanceCounter(&mut q);
 ((q/FREQ) as u64)*1000+(((q%FREQ) as u64)*1000)/(FREQ as u64)
}
unsafe fn event(i:usize)->Event {read(addr_of!(EVENTS).cast::<Event>().add(i))}
unsafe fn status(s:*const u16){SetWindowTextW(STATUS,s);}
unsafe fn refresh(){
 let idle=MODE==0;
 EnableWindow(REC,(MODE!=2) as i32);
 EnableWindow(PLAY,(idle && COUNT>0 && STOP_HOTKEY) as i32);
 EnableWindow(STOP,(!idle) as i32);
 EnableWindow(OPEN,idle as i32); EnableWindow(SAVE,(idle && COUNT>0) as i32);
 EnableWindow(SPEED_BTN,idle as i32); EnableWindow(LOOP_BTN,idle as i32); EnableWindow(PIN_BTN,idle as i32);
 SetWindowTextW(REC,if MODE==1 {w!("End F8")} else {w!("Rec F8")});
}
unsafe fn ready(){
 let mut out=[0u16;48]; let prefix=b"Ready | "; let mut n=0;
 for b in prefix {out[n]=*b as u16;n+=1;}
 let mut digits=[0u16;10];let mut d=0;let mut v=COUNT;
 loop {digits[d]=(v%10) as u16+48;d+=1;v/=10;if v==0{break;}}
 while d>0 {d-=1;out[n]=digits[d];n+=1;}
 for b in b" events" {out[n]=*b as u16;n+=1;}
 status(out.as_ptr());
}
unsafe fn release_hooks(){
 if KEY_HOOK!=0{UnhookWindowsHookEx(KEY_HOOK);KEY_HOOK=0;}
 if MOUSE_HOOK!=0{UnhookWindowsHookEx(MOUSE_HOOK);MOUSE_HOOK=0;}
}
unsafe fn record_event(kind:u32,a:i32,b:i32,c:u32){
 if MODE!=1{return;}
 let elapsed=now().saturating_sub(START);
 if COUNT>=MAX || elapsed>=MAX_MS as u64 {
   if !LIMIT_POSTED { LIMIT_POSTED=PostMessageW(MAIN,0x8001,0,0)!=0; } return;
 }
 write(addr_of_mut!(EVENTS).cast::<Event>().add(COUNT),Event{t:elapsed as u32,kind,a,b,c});COUNT+=1;
}
unsafe extern "system" fn key_hook(code:i32,_w:W,l:L)->L{
 if code==0 && MODE==1 {
  let k=&*(l as *const KeyboardHook);
  if k.flags&0x10==0 && !(0x77..=0x79).contains(&k.vk) && GetForegroundWindow()!=MAIN {
   record_event(1,k.vk as i32,k.scan as i32,k.flags&0x81);
  }
 }
 CallNextHookEx(0,code,_w,l)
}
unsafe extern "system" fn mouse_hook(code:i32,w:W,l:L)->L{
 if code==0 && MODE==1 && (0x200..=0x20e).contains(&w) {
  let m=&*(l as *const MouseHook);
  if m.flags&1==0 && GetAncestor(WindowFromPoint(m.pt),2)!=MAIN {
   match w {0x200|0x201|0x202|0x204|0x205|0x207|0x208|0x20a|0x20b|0x20c|0x20e=>record_event(w as u32,m.pt.x,m.pt.y,m.data),_=>{}}
  }
 }
 CallNextHookEx(0,code,w,l)
}
unsafe fn start_record(){
 if MODE!=0{return;}
 KEY_HOOK=SetWindowsHookExW(13,Some(key_hook),INST,0);
 MOUSE_HOOK=SetWindowsHookExW(14,Some(mouse_hook),INST,0);
 if KEY_HOOK==0||MOUSE_HOOK==0{release_hooks();status(w!("Could not record input"));return;}
 COUNT=0;LIMIT_POSTED=false;START=now();MODE=1;refresh();status(w!("Recording | F8 to finish"));
}
unsafe fn end_record(){
 if MODE!=1{return;}
 MODE=0;release_hooks();refresh();ready();
}
unsafe fn send_key(vk:u16,scan:u16,flags:u32)->bool{
 let scan_mode=scan!=0;
 let input=Input{kind:1,data:InputData{key:KeyInput{vk:if scan_mode{0}else{vk},scan,flags:flags|if scan_mode{8}else{0},time:0,extra:0}}};
 SendInput(1,&input,size_of::<Input>() as i32)==1
}
unsafe fn send_mouse(flags:u32,data:u32)->bool{
 let input=Input{kind:0,data:InputData{mouse:MouseInput{dx:0,dy:0,data,flags,time:0,extra:0}}};
 SendInput(1,&input,size_of::<Input>() as i32)==1
}
unsafe fn release_inputs()->bool{
 let mut ok=true;
 let keys=addr_of_mut!(KEYS).cast::<u32>();
 for i in 0..256 {
  let k=read(keys.add(i));
  if k!=0{let vk=i as u16;let scan=(k&0xffff) as u16;let flags=2|((k>>16)&1);if !send_key(vk,scan,flags)&&!send_key(vk,scan,flags){ok=false;}write(keys.add(i),0);}
 }
 if BUTTONS&1!=0&&!send_mouse(4,0)&&!send_mouse(4,0){ok=false;}
 if BUTTONS&2!=0&&!send_mouse(16,0)&&!send_mouse(16,0){ok=false;}
 if BUTTONS&4!=0&&!send_mouse(64,0)&&!send_mouse(64,0){ok=false;}
 if BUTTONS&8!=0&&!send_mouse(256,1)&&!send_mouse(256,1){ok=false;}
 if BUTTONS&16!=0&&!send_mouse(256,2)&&!send_mouse(256,2){ok=false;}
 BUTTONS=0;ok
}
unsafe fn finish_play(message:*const u16){
 if MODE!=2{return;}MODE=0;let released=release_inputs();
 if TIMER{timeEndPeriod(1);TIMER=false;}
 refresh();if !released{status(w!("Release blocked; check held inputs"));}else if message.is_null(){ready();}else{status(message);}
}
unsafe fn start_play(){
 if MODE!=0||COUNT==0{return;} if !STOP_HOTKEY{status(w!("F10 unavailable: playback disabled"));return;}
 if GetForegroundWindow()==MAIN && PREV!=0 && IsWindow(PREV)!=0 {SetForegroundWindow(PREV);}
 // Never start injecting keys into MacroTask itself.
 INDEX=0;FINAL_DELAY=false;REMAINING=REPEAT;MODE=2;START=now()+350;
 TIMER=timeBeginPeriod(1)==0;refresh();status(w!("Playing | F10 to stop"));
}
unsafe fn dispatch_event(e:Event)->bool{
 if e.kind==1 {
  if GetForegroundWindow()==MAIN{return false;}
  let up=e.c&0x80!=0;let ext=e.c&1;
  if !send_key(e.a as u16,e.b as u16,ext|if up{2}else{0}){return false;}
  if (1..256).contains(&e.a){
   write(addr_of_mut!(KEYS).cast::<u32>().add(e.a as usize),if up{0}else{0x80000000|(ext<<16)|(e.b as u32&0xffff)});
  }
  return true;
 }
 if SetCursorPos(e.a,e.b)==0{return false;}
 if e.kind==0x200{return true;}
 // Stop rather than interacting with our own controls.
 if GetAncestor(WindowFromPoint(Point{x:e.a,y:e.b}),2)==MAIN{return false;}
 let (flag,data,down,up)=match e.kind {
  0x201=>(2,0,1,0),0x202=>(4,0,0,1),
  0x204=>(8,0,2,0),0x205=>(16,0,0,2),
  0x207=>(32,0,4,0),0x208=>(64,0,0,4),
  0x20a=>(0x800,(e.c>>16) as i16 as i32 as u32,0,0),
  0x20e=>(0x1000,(e.c>>16) as i16 as i32 as u32,0,0),
  0x20b=>(128,e.c>>16,if e.c>>16==1{8}else{16},0),
  0x20c=>(256,e.c>>16,0,if e.c>>16==1{8}else{16}),
  _=>return false
 };
 if !send_mouse(flag,data){return false;}
 BUTTONS=(BUTTONS|down)&!up;true
}
unsafe fn playback_tick()->u32{
 if MODE==1{
  let elapsed=now().saturating_sub(START);
  if elapsed>=MAX_MS as u64 || COUNT>=MAX{end_record();status(w!("Recording limit reached"));return u32::MAX;}
  return (MAX_MS as u64-elapsed) as u32;
 }
 if MODE!=2{return u32::MAX;}
 let n=now();
 if n<START{return (START-n).min(1000) as u32;}
 if FINAL_DELAY{FINAL_DELAY=false;INDEX=0;}
 // Bound work per cycle so UI and emergency hotkeys remain responsive.
 let mut budget=16;
 while INDEX<COUNT && budget>0{
  let e=event(INDEX);let due=START+(e.t as u64*100)/(SPEED as u64);
  let n=now();if n<due{return (due-n).min(1000) as u32;}
  if !dispatch_event(e){finish_play(w!("Playback stopped: input blocked"));return u32::MAX;}
  INDEX+=1;budget-=1;
 }
 if INDEX==COUNT{
  if !release_inputs(){finish_play(w!("Release blocked; check held inputs"));return u32::MAX;}
  if REPEAT==0 || REMAINING>1 {
   if REPEAT!=0{REMAINING-=1;}
   FINAL_DELAY=true;START=now()+250;return 250;
  }
  finish_play(null());return u32::MAX;
 }
 0
}
unsafe fn valid(e:Event,prev:u32)->bool{
 if e.t<prev||e.t>MAX_MS{return false;}
 match e.kind{
  1=>(1..=254).contains(&e.a)&&!(0x77..=0x79).contains(&e.a)&&(0..=65535).contains(&e.b)&&e.c&!0x81==0,
  0x200|0x201|0x202|0x204|0x205|0x207|0x208|0x20a|0x20e=>true,
  0x20b|0x20c=>matches!(e.c>>16,1|2),
  _=>false
 }
}
unsafe fn read_exact(h:H,buf:*mut u8,len:u32)->bool{let mut n=0;ReadFile(h,buf,len,&mut n,null_mut())!=0&&n==len}
unsafe fn write_exact(h:H,buf:*const u8,len:u32)->bool{let mut n=0;WriteFile(h,buf,len,&mut n,null_mut())!=0&&n==len}
const MAGIC:u32=0x31504f4c; // LOP1
unsafe fn file_dialog(save:bool){
 if MODE!=0 || (save&&COUNT==0){return;}
 write(addr_of_mut!(PATH).cast::<u16>(),0);
 let mut f:OpenFile=core::mem::zeroed();
 f.size=size_of::<OpenFile>() as u32;f.owner=MAIN;f.filter=w!("MacroTask macros (*.loop)\0*.loop\0All files\0*.*\0");
 f.filter_index=1;f.file=addr_of_mut!(PATH).cast::<u16>();f.max_file=1024;f.default_ext=w!("loop");
 f.flags=0x80000|0x800|0x4|0x8|if save{2}else{0x1000};
 DIALOG=true;
 let ok=if save{GetSaveFileNameW(&mut f)}else{GetOpenFileNameW(&mut f)};
 DIALOG=false;
 if ok==0{if CommDlgExtendedError()!=0{status(w!("File dialog failed"));}return;}
 let h=CreateFileW(f.file,if save{0x40000000}else{0x80000000},if save{0}else{1},null_mut(),if save{2}else{3},0x80,0);
 if h == -1 {status(w!("Cannot open file"));return;}
 if save{
  let header=[MAGIC,COUNT as u32];
  let ok=write_exact(h,header.as_ptr().cast(),8)&&write_exact(h,addr_of!(EVENTS).cast(),(COUNT*20) as u32);
  CloseHandle(h);status(if ok{w!("Macro saved")}else{w!("Save failed")});return;
 }
 let mut header=[0u32;2];let mut ok=read_exact(h,header.as_mut_ptr().cast(),8);
 let count=header[1] as usize;
 ok=ok&&header[0]==MAGIC&&count>0&&count<=MAX;
 if ok{ok=read_exact(h,addr_of_mut!(LOADING).cast(),(count*20) as u32);}
 if ok{let mut tail=0u8;let mut n=0;ok=ReadFile(h,&mut tail,1,&mut n,null_mut())!=0&&n==0;}
 CloseHandle(h);
 if ok {
  let mut last=0;
  for i in 0..count {let e=read(addr_of!(LOADING).cast::<Event>().add(i));if !valid(e,last){ok=false;break;}last=e.t;}
 }
 if !ok{status(w!("Invalid or unsupported macro"));return;}
 for i in 0..count{write(addr_of_mut!(EVENTS).cast::<Event>().add(i),read(addr_of!(LOADING).cast::<Event>().add(i)));}
 COUNT=count;refresh();ready();
}
unsafe fn control(class:*const u16,title:*const u16,id:i32,x:i32,y:i32,width:i32,height:i32,style:u32)->H{
 let h=CreateWindowExW(0,class,title,0x50000000|style,x,y,width,height,MAIN,id as H,INST,null_mut());
 SendMessageW(h,0x30,GetStockObject(17) as W,1);h
}
unsafe fn command(id:u32){
 if DIALOG{return;}
 match id{
  101=>if MODE==1{end_record();}else{start_record();},
  102=>start_play(),
  103=>if MODE==1{end_record();}else{finish_play(null());},
  104=>file_dialog(false),105=>file_dialog(true),
  106=>if MODE==0{SPEED=match SPEED{50=>100,100=>200,200=>400,_=>50};SetWindowTextW(SPEED_BTN,match SPEED{50=>w!("0.5x"),100=>w!("1x"),200=>w!("2x"),_=>w!("4x")});},
  107=>if MODE==0{
   REPEAT=match REPEAT{1=>2,2=>5,5=>10,10=>0,_=>1};
   SetWindowTextW(LOOP_BTN,match REPEAT{1=>w!("Once"),2=>w!("2 runs"),5=>w!("5 runs"),10=>w!("10 runs"),_=>w!("Loop")});
  },
  108=>if MODE==0{
   let next=!PINNED;
   if SetWindowPos(MAIN,if next{-1}else{-2},0,0,0,0,0x13)!=0{
    PINNED=next;SetWindowTextW(PIN_BTN,if PINNED{w!("Pin: on")}else{w!("Pin: off")});
   }else{status(w!("Could not change pin"));}
  },
  _=>{}
 }
}
unsafe extern "system" fn wnd(h:H,m:u32,wparam:W,l:L)->L{
 match m{
  0x0006=>{if wparam&0xffff!=0&&l!=0&&l!=h{PREV=l;}0},
  0x0111=>{if wparam>>16==0{command((wparam&0xffff) as u32);}0},
  0x0312=>{command(wparam as u32);0},
  0x8001=>{if MODE==1{end_record();status(w!("Recording limit reached"));}0},
  0x0010=>{DestroyWindow(h);0},
  0x0002=>{if MODE==2{finish_play(null());}release_hooks();for i in 101..=103{UnregisterHotKey(h,i);}PostQuitMessage(0);0},
  _=>DefWindowProcW(h,m,wparam,l)
 }
}
#[no_mangle] pub unsafe extern "system" fn macrotask_entry()->!{
 INST=GetModuleHandleW(null());let mut freq=0;
 if QueryPerformanceFrequency(&mut freq)==0||freq<=0{ExitProcess(1);}FREQ=freq;
 let c=WndClass{style:0,proc:Some(wnd),cls_extra:0,wnd_extra:0,inst:INST,icon:LoadIconW(0,32512usize as *const u16),cursor:LoadCursorW(0,32512usize as *const u16),bg:16,menu:null(),class:w!("MacroTaskWindow")};
 if RegisterClassW(&c)==0{ExitProcess(2);}
 let mut bounds=Rect{left:0,top:0,right:308,bottom:94};
 if AdjustWindowRectEx(&mut bounds,0x00c80000,0,8)==0{ExitProcess(3);}
 MAIN=CreateWindowExW(8,w!("MacroTaskWindow"),w!("MacroTask"),0x00c80000,0x80000000u32 as i32,0x80000000u32 as i32,bounds.right-bounds.left,bounds.bottom-bounds.top,0,0,INST,null_mut());
 if MAIN==0{ExitProcess(3);}
 REC=control(w!("BUTTON"),w!("Record"),101,8,8,71,27,0x10000);
 PLAY=control(w!("BUTTON"),w!("Play F9"),102,84,8,71,27,0x10000);
 STOP=control(w!("BUTTON"),w!("Stop F10"),103,160,8,71,27,0x10000);
 SPEED_BTN=control(w!("BUTTON"),w!("1x"),106,236,8,64,27,0x10000);
 OPEN=control(w!("BUTTON"),w!("Open"),104,8,40,71,25,0x10000);
 SAVE=control(w!("BUTTON"),w!("Save"),105,84,40,71,25,0x10000);
 LOOP_BTN=control(w!("BUTTON"),w!("Once"),107,160,40,71,25,0x10000);
 PIN_BTN=control(w!("BUTTON"),w!("Pin: on"),108,236,40,64,25,0x10000);
 STATUS=control(w!("STATIC"),w!("Ready"),109,9,70,292,20,0);
 if REC==0||PLAY==0||STOP==0||OPEN==0||SAVE==0||SPEED_BTN==0||LOOP_BTN==0||PIN_BTN==0||STATUS==0{ExitProcess(4);}
 let a=RegisterHotKey(MAIN,101,0x4000,0x77);
 let b=RegisterHotKey(MAIN,102,0x4000,0x78);
 let c=RegisterHotKey(MAIN,103,0x4000,0x79);
 STOP_HOTKEY=c!=0;HOTKEYS=a!=0&&b!=0&&c!=0;
 refresh();ShowWindow(MAIN,5);UpdateWindow(MAIN);
 if !HOTKEYS{DIALOG=true;MessageBoxW(MAIN,w!("One or more hotkeys are unavailable. If F10 is unavailable, playback is disabled for safety."),w!("MacroTask"),0x30);DIALOG=false;}
 let mut msg:Msg=core::mem::zeroed();
 loop{
  let mut budget=128; while budget>0 && PeekMessageW(&mut msg,0,0,0,1)!=0{ budget-=1;
   if msg.message==0x12{ExitProcess(0);}TranslateMessage(&msg);DispatchMessageW(&msg);
  }
  let wait=playback_tick();
  MsgWaitForMultipleObjectsEx(0,null(),wait,0x04ff,4);
 }
}
#[panic_handler] fn panic(_: &PanicInfo)->!{unsafe{ExitProcess(101)}}

// Supply CRT memory primitives without introducing a C runtime dependency.
// Volatile byte accesses prevent LLVM from rewriting these bodies as calls to themselves.
#[no_mangle] pub unsafe extern "C" fn memcpy(d:*mut u8,s:*const u8,n:usize)->*mut u8{
 for i in 0..n{core::ptr::write_volatile(d.add(i),core::ptr::read_volatile(s.add(i)));}d
}
#[no_mangle] pub unsafe extern "C" fn memset(d:*mut u8,v:i32,n:usize)->*mut u8{
 for i in 0..n{core::ptr::write_volatile(d.add(i),v as u8);}d
}
#[no_mangle] pub unsafe extern "C" fn memmove(d:*mut u8,s:*const u8,n:usize)->*mut u8{
 if (d as usize)<(s as usize){memcpy(d,s,n);}else{let mut i=n;while i!=0{i-=1;core::ptr::write_volatile(d.add(i),core::ptr::read_volatile(s.add(i)));}}d
}
#[no_mangle] pub unsafe extern "C" fn memcmp(a:*const u8,b:*const u8,n:usize)->i32{
 for i in 0..n{let d=core::ptr::read_volatile(a.add(i)) as i32-core::ptr::read_volatile(b.add(i)) as i32;if d!=0{return d;}}0
}

