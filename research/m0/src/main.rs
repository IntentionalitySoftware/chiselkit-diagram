use std::{io::{self,BufRead},time::Instant};
fn main(){
    let reps=std::env::args().nth(1).unwrap_or("1".into()).parse::<usize>().unwrap();
    for line in io::stdin().lock().lines(){
        let line=line.unwrap();
        let mut last=Vec::new();
        let mut times=Vec::new();
        for _ in 0..reps{
            let start=Instant::now();
            last=probe::run(line.as_bytes());
            times.push(start.elapsed().as_secs_f64()*1000.);
        }
        println!("[{:?},{}]",times,std::str::from_utf8(&last).unwrap());
    }
}
