use strict; use warnings;
my $base = 'D:\AI\CC\Office Offline ISO\src\crates\officeiso-winui\src';
my $examples = 'D:\AI\CC\Office Offline ISO\src\crates\officeiso-installer\examples';

sub patch {
    my ($file, $pairs) = @_;
    open(my $f, '<', $file) or die "$file: $!";
    local $/; my $src = <$f>; close $f;
    for my $pair (@$pairs) {
        my ($old, $new) = @$pair;
        die "$file: pattern not found:\n$old\n" unless index($src, $old) >= 0;
        $src =~ s/\Q$old\E/$new/;
    }
    open(my $out, '>', $file) or die "$file: $!";
    print $out $src; close $out;
    print "patched $file\n";
}

# Window::register_string so the app registers into the window's table.
patch("$base/window.rs", [
    ['    pub fn set_on_command(&mut self, handler: CommandHandler) {',
     '    /// Registers a localized string in the window\'s table; the returned
    /// key can be used with [`Window::add_localized`].
    pub fn register_string(&mut self, zh: &str, en: &str, ja: &str) -> StrKey {
        self.with_state(|state| state.strings.add(zh, en, ja))
    }

    pub fn set_on_command(&mut self, handler: CommandHandler) {'],
]);

# Demo: register on the window, not a local table.
patch("$examples/ui-demo.rs", [
    ['    let mut strings = officeiso_winui::Strings::new(language);
    let _ = &mut strings; // registered keys below; switch buttons re-resolve them
    let title = strings.add("演示窗口标题", "Demo window title", "デモ ウィンドウ タイトル");
    let check_text = strings.add("复选框控件", "Checkbox control", "チェックボックス");
    let radio_text = strings.add("单选按钮控件", "Radio button control", "ラジオ ボタン");
    let run_text = strings.add("开始后台任务", "Start background task", "バックグラウンド実行");
    let link_text = strings.add("项目主页", "Project home", "プロジェクト ホーム");',
     '    let title = window.register_string("演示窗口标题", "Demo window title", "デモ ウィンドウ タイトル");
    let check_text = window.register_string("复选框控件", "Checkbox control", "チェックボックス");
    let radio_text = window.register_string("单选按钮控件", "Radio button control", "ラジオ ボタン");
    let run_text = window.register_string("开始后台任务", "Start background task", "バックグラウンド実行");
    let link_text = window.register_string("项目主页", "Project home", "プロジェクト ホーム");'],
]);

print "done\n";
