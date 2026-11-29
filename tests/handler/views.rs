use crate::common::{DUMP, app, paste, screen};

#[tokio::test]
async fn the_diff_screen_renders_with_nothing_read() {
    let mut app = app().await;
    paste(&mut app, DUMP);
    let screen = screen(&mut app);
    assert!(
        screen.contains("0 changed, 0 same, 2 unread | Diff"),
        "{screen}"
    );
    assert!(screen.contains("[Tab] Changed"), "{screen}");
}
