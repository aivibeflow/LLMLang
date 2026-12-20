use std::{env,fs::File,io::Read,os::fd::AsRawFd,path::PathBuf};
struct Lease { file: Option<File>, name: &'static str }
impl Lease {
 fn open(path:&str,name:&'static str)->Self {
    let mut f=File::open(path).unwrap();
    let mut one=[0u8;1]; f.read_exact(&mut one).unwrap(); assert_eq!(one,[42]);
    println!("open:{name}");
    Self{file:Some(f),name}
 }
}
impl Drop for Lease {
 fn drop(&mut self) {
  let file=self.file.take().unwrap(); let fd=file.as_raw_fd();
  drop(file);
  assert!(std::fs::read_link(PathBuf::from(format!("/proc/self/fd/{fd}"))).is_err());
  println!("close:{}",self.name);
 }
}
struct Ready { count: u8, _b: Lease, _a: Lease }
fn work(args:&[String])->i32 {
 let (fixture,policy,domain,case)=(&args[1],&args[2],&args[3],&args[4]);
 let count:u8=args[5].parse().unwrap();
 let a=Lease::open(fixture,"A");
 if case=="fail-a" { println!("fail:A"); return 2; }
 let b=Lease::open(fixture,"B");
 assert_ne!(a.file.as_ref().unwrap().as_raw_fd(),b.file.as_ref().unwrap().as_raw_fd());
 if case=="fail-b" { println!("fail:B"); return 2; }
 if policy=="validated" && (count>8 || (count==0 && domain=="positive")) {
   println!("reject:domain"); return 3;
 }
 let value=Ready{count,_b:b,_a:a};
 println!("publish:{}",value.count);
 drop(value);
 0
}
fn main(){let args:Vec<String>=env::args().collect(); std::process::exit(work(&args));}
