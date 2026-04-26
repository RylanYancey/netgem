use gilrs::Gilrs;

fn hej() {
    let mut ctx = Gilrs::new().unwrap();
    while let Some(ev) = ctx.next_event_blocking(None) {}
}
