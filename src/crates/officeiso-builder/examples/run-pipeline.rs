//! Runs the full builder pipeline headlessly (development/QA):
//!   cargo run -p officeiso-builder --release --example run-pipeline -- \
//!     <output-dir> <langs e.g. zh-cn,en-us> <archs e.g. x64,x86> [build]
//!
//! Uses the same code the wizard's progress page drives; prints every
//! status line and the final artifact.

use officeiso_core::manifest::Architecture;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: run-pipeline <out-dir> <langs> <archs> [build]");
        std::process::exit(2);
    }
    let input = officeiso_builder::ui::PipelineInput {
        language: officeiso_core::UiLanguage::En,
        ltsc_year: args.get(4).and_then(|v| v.parse().ok()).unwrap_or(2024),
        build: args.get(3).cloned().unwrap_or_default(),
        architectures: args[2]
            .split(',')
            .map(|id| Architecture::from_id(id.trim()).expect("arch id"))
            .collect(),
        products: {
            let year = args
                .get(4)
                .and_then(|v| v.parse::<u16>().ok())
                .unwrap_or(2024);
            officeiso_core::catalog::products_for_year(year)
                .iter()
                .filter(|p| {
                    p.default_selected
                        || p.id.starts_with("VisioPro")
                        || p.id.starts_with("ProjectPro")
                })
                .map(|p| p.id.to_string())
                .collect()
        },
        languages: args[1].split(',').map(|s| s.trim().to_string()).collect(),
        volume_label: "OLTSC2024".to_string(),
        output_dir: args[0].clone(),
        output_name: String::new(),
        default_products: Vec::new(),
        cache_dir: String::new(),
    };
    let mut report = |event: officeiso_builder::pipeline::Event| {
        match event {
            officeiso_builder::pipeline::Event::Step { index, text } => {
                println!(
                    "[{}/{}] {}",
                    index + 1,
                    officeiso_builder::pipeline::STEP_COUNT,
                    text
                );
            }
            officeiso_builder::pipeline::Event::Detail(text) => println!("    {text}"),
            officeiso_builder::pipeline::Event::Fraction(value) => {
                println!("    {:.0}%", value * 100.0);
            }
        }
        Ok::<(), officeiso_builder::pipeline::Failure>(())
    };
    match officeiso_builder::pipeline::run(
        &input,
        &officeiso_builder::pipeline::Cancel::new(),
        &mut report,
    ) {
        Ok(outcome) => {
            println!(
                "OK {} {:.2} GB SHA256={}",
                outcome.iso_path.display(),
                outcome.bytes as f64 / 1e9,
                outcome.sha256
            );
        }
        Err(error) => {
            eprintln!("FAILED: {error}");
            std::process::exit(1);
        }
    }
}
