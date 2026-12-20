use std::thread::sleep;
use std::time::Duration;

use netdev::Interface;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut iface = netdev::default_interface()?;
    println!(
        "Monitoring default interface: [{}]{}\n",
        iface.index, iface.name
    );

    // Counters can reset or wrap, especially on Apple platforms.
    print_stats(&iface);

    for i in 1..=3 {
        sleep(Duration::from_secs(1));
        iface.update_stats()?;
        println!("\n[Update {}]", i);
        print_stats(&iface);
    }

    Ok(())
}

fn print_stats(iface: &Interface) {
    match &iface.stats {
        Some(stats) => {
            println!(
                "RX: {:>12} bytes, TX: {:>12} bytes",
                stats.rx_bytes, stats.tx_bytes
            );
            if let Some(timestamp) = stats.timestamp {
                println!("Collected at {timestamp:?}");
            }
        }
        None => {
            println!("No statistics available for interface: {}", iface.name);
        }
    }
}
