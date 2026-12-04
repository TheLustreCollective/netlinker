#[cfg(target_os = "linux")]
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), netlinker::Error> {
    use netlinker::Client;
    use netlinker_examples::nlctrl::NlctrlClient;

    let mut genl = Client::connect()?;
    let mut nlctrl = NlctrlClient::new(&mut genl);
    let mut families = nlctrl.getfamily_dump().await?;

    while let Some(x) = families.next().await? {
        println!("{:>3} {} version {}", x.family_id, x.family_name, x.version);
    }

    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {
    println!(
        "The families example needs Linux: it reads the generic netlink families of the kernel."
    );
}
