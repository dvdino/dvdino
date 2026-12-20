//! Невелика консольна утиліта для перевірки IMAPI2 в CI та вручну:
//!
//!   dvdino-iso iso <папка-з-VIDEO_TS> <вихід.iso> [--dl] [--label НАЗВА]
//!   dvdino-iso drives
use std::sync::atomic::AtomicBool;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("iso") if args.len() >= 3 => {
            let dl = args.iter().any(|a| a == "--dl");
            let label = args
                .iter()
                .position(|a| a == "--label")
                .and_then(|i| args.get(i + 1))
                .map(|s| dvdino_imapi::volume_label(s))
                .unwrap_or_else(|| "DVDINO".into());
            let cancel = AtomicBool::new(false);
            let mut last = 0u64;
            let r = dvdino_imapi::make_iso(
                args[1].as_ref(),
                args[2].as_ref(),
                &label,
                dl,
                &cancel,
                &mut |done, total| {
                    let pct = (done * 100).checked_div(total).unwrap_or(0);
                    if pct >= last + 10 || done == total {
                        println!("{pct}% ({done} / {total})");
                        last = pct;
                    }
                },
            );
            match r {
                Ok(()) => {
                    println!("ISO готовий: {}", args[2]);
                    0
                }
                Err(e) => {
                    eprintln!("Помилка: {e}");
                    1
                }
            }
        }
        Some("drives") => match dvdino_imapi::list_drives() {
            Ok(list) => {
                println!("Приводів: {}", list.len());
                for d in list {
                    println!("{} {} — {:?}", d.letter, d.name, d.media);
                }
                0
            }
            Err(e) => {
                eprintln!("Помилка: {e}");
                1
            }
        },
        _ => {
            eprintln!("dvdino-iso iso <папка> <вихід.iso> [--dl] [--label НАЗВА]\ndvdino-iso drives");
            2
        }
    };
    std::process::exit(code);
}
