use jackioh_scans::{rust_sources, string_literals};
fn main(){
 for d in ["crates/engine/src","crates/cards/src","crates/shared/src/face","crates/shared/src/log"]{
  let mut f=vec![]; rust_sources(std::path::Path::new(d),&mut f); f.sort();
  for p in f { let t=std::fs::read_to_string(&p).unwrap();
   for l in string_literals(&t){
     let mut s=String::new(); let mut depth=0; for c in l.text.chars(){ match c {'{'=>depth+=1,'}'=>depth-=1,_ if depth==0=>s.push(c),_=>{if false{}}}; if depth>0 && c=='{' {s.push(' ')} }
     let own=s.split(|c:char|!c.is_alphabetic()).filter(|w|!w.is_empty()).count();
     if own==1 { println!("{}:{}\t{:?}\t{:?}\t{:?}",p.display(),l.line,l.text,l.before.chars().rev().take(40).collect::<String>().chars().rev().collect::<String>(),l.inside.last()); }
   }}}
}
