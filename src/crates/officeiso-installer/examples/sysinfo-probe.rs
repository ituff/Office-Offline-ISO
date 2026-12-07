//! Development probe for development plan task 0.4 (R-03): run the same
//! code as the 32-bit and the 64-bit build on a 64-bit Windows and compare
//! the output — every line must match.
//!
//!   cargo run -p officeiso-installer --release --target i686-pc-windows-msvc --example sysinfo-probe
//!   cargo run -p officeiso-installer --release --target x86_64-pc-windows-msvc --example sysinfo-probe

use officeiso_winui::sysinfo;

fn main() {
    println!("pointer_width_bits={}", std::mem::size_of::<usize>() * 8);
    println!("is_wow64_process={}", sysinfo::is_wow64_process());
    println!("os_architecture={:?}", sysinfo::os_architecture());

    let office = sysinfo::installed_click_to_run_office();
    println!(
        "ctr_product_ids={}",
        office.product_ids.as_deref().unwrap_or("<missing>")
    );
    println!(
        "ctr_platform={}",
        office.platform.as_deref().unwrap_or("<missing>")
    );
    println!(
        "ctr_version={}",
        office.version.as_deref().unwrap_or("<missing>")
    );

    match sysinfo::sysnative_dir() {
        Some(dir) => println!("sysnative={}", dir),
        None => println!("sysnative=<absent>"),
    }
    println!("program_files={}", sysinfo::program_files_dir());
    match sysinfo::program_files_x86_dir() {
        Some(dir) => println!("program_files_x86={}", dir),
        None => println!("program_files_x86=<absent>"),
    }

    // ospp.vbs location by Office bitness, as the installer resolves it.
    let platform = office.platform.as_deref().unwrap_or("x64");
    let root = match platform {
        "x86" => {
            sysinfo::program_files_x86_dir().unwrap_or_else(|| "C:\\Program Files (x86)".into())
        }
        _ => sysinfo::program_files_dir(),
    };
    println!("ospp_dir={root}\\Microsoft Office\\root\\Office16");
}
