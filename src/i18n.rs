use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Locale {
    #[serde(rename = "zh-CN")]
    #[default]
    ZhCn,
    #[serde(rename = "ja-JP")]
    JaJp,
    #[serde(rename = "en-US")]
    EnUs,
}

impl Locale {
    pub const ALL: [Locale; 3] = [Locale::ZhCn, Locale::JaJp, Locale::EnUs];

    pub fn display_name(self) -> &'static str {
        match self {
            Locale::ZhCn => "简体中文 (zh-CN)",
            Locale::JaJp => "日本語 (ja-JP)",
            Locale::EnUs => "English (US)",
        }
    }

    pub fn text(self) -> &'static Strings {
        match self {
            Locale::ZhCn => &ZH_CN,
            Locale::JaJp => &JA_JP,
            Locale::EnUs => &EN_US,
        }
    }
}

pub struct Strings {
    // Top bar
    pub app_subtitle: &'static str,
    pub status_error: &'static str,
    pub status_capturing: &'static str,
    pub status_running: &'static str,
    pub status_paused: &'static str,
    pub no_gamepad: &'static str,
    pub btn_pause: &'static str,
    pub btn_start: &'static str,

    // Config bar
    pub label_config_file: &'static str,
    pub btn_load: &'static str,
    pub btn_apply: &'static str,
    pub btn_save_apply: &'static str,
    pub btn_reset_default: &'static str,
    pub menu_builtin_profiles: &'static str,
    pub profile_desktop_label: &'static str,
    pub profile_navigation_label: &'static str,
    pub profile_disabled_label: &'static str,
    pub badge_unsaved: &'static str,

    // Tabs
    pub tab_buttons: &'static str,
    pub tab_sticks: &'static str,
    pub tab_general: &'static str,
    pub tab_fast_switch: &'static str,
    pub tab_toml: &'static str,
    pub tab_preferences: &'static str,
    pub tab_about: &'static str,

    // Buttons tab
    pub buttons_hint: &'static str,
    pub group_face: &'static str,
    pub group_triggers: &'static str,
    pub group_dpad: &'static str,
    pub group_menu_sticks: &'static str,
    pub capture_prompt: &'static str,
    pub capture_prompt_short: &'static str,
    pub click_to_bind: &'static str,
    pub click_to_bind_short: &'static str,
    pub click_to_bind_tooltip: &'static str,
    pub manual_input_hint: &'static str,
    pub btn_cancel: &'static str,
    pub btn_done: &'static str,
    pub tooltip_manual_edit: &'static str,
    pub menu_presets: &'static str,
    pub preset_clear: &'static str,

    // Quick action labels
    pub qa_mouse_left: &'static str,
    pub qa_mouse_right: &'static str,
    pub qa_mouse_middle: &'static str,
    pub qa_mouse_back: &'static str,
    pub qa_mouse_forward: &'static str,
    pub qa_scroll_up: &'static str,
    pub qa_scroll_down: &'static str,
    pub qa_scroll_left: &'static str,
    pub qa_scroll_right: &'static str,
    pub qa_space: &'static str,
    pub qa_enter: &'static str,
    pub qa_esc: &'static str,
    pub qa_shift: &'static str,
    pub qa_ctrl: &'static str,
    pub qa_tab: &'static str,
    pub qa_alt_tab: &'static str,
    pub qa_copy: &'static str,
    pub qa_paste: &'static str,

    // Sticks tab
    pub left_stick_title: &'static str,
    pub right_stick_title: &'static str,
    pub label_mode: &'static str,
    pub mode_none: &'static str,
    pub mode_keys: &'static str,
    pub mode_mouse: &'static str,
    pub mode_scroll: &'static str,
    pub stick_disabled_hint: &'static str,
    pub checkbox_custom_deadzone: &'static str,
    pub dir_up: &'static str,
    pub dir_down: &'static str,
    pub dir_left: &'static str,
    pub dir_right: &'static str,
    pub label_sensitivity: &'static str,
    pub label_curve: &'static str,
    pub checkbox_invert_x: &'static str,
    pub checkbox_invert_y: &'static str,
    pub label_scroll_speed: &'static str,
    pub checkbox_invert_h: &'static str,
    pub checkbox_invert_v: &'static str,

    // General tab
    pub label_poll_rate: &'static str,
    pub label_default_deadzone: &'static str,
    pub label_trigger_threshold: &'static str,
    pub label_target_gamepad: &'static str,
    pub all_gamepads: &'static str,
    pub label_log_events: &'static str,
    pub checkbox_log_events: &'static str,
    pub section_detected_gamepads: &'static str,
    pub no_gamepads_detected: &'static str,
    pub badge_connected: &'static str,
    pub badge_disconnected: &'static str,
    pub section_live_events: &'static str,
    pub no_events_yet: &'static str,

    // TOML Preview tab
    pub toml_preview_title: &'static str,
    pub btn_copy_toml: &'static str,
    pub notice_copied_toml: &'static str,

    // Preferences tab
    pub pref_title: &'static str,
    pub pref_subtitle: &'static str,
    pub pref_language: &'static str,
    pub pref_theme: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub pref_ui_scale: &'static str,
    pub pref_auto_start: &'static str,
    pub pref_auto_start_desc: &'static str,
    pub pref_side_wheel: &'static str,
    pub pref_side_wheel_desc: &'static str,
    pub pref_remember_path: &'static str,
    pub pref_remember_path_desc: &'static str,
    pub pref_app_config_path: &'static str,
    pub pref_btn_reset: &'static str,
    pub pref_save_hint: &'static str,

    // Fast Switch tab
    pub fs_title: &'static str,
    pub fs_subtitle: &'static str,
    pub fs_enable: &'static str,
    pub fs_active_profile: &'static str,
    pub fs_default_profile: &'static str,
    pub fs_last_app: &'static str,
    pub fs_no_app_yet: &'static str,
    pub fs_btn_add_rule: &'static str,
    pub fs_btn_add_from_last: &'static str,
    pub fs_col_name: &'static str,
    pub fs_col_process: &'static str,
    pub fs_col_title: &'static str,
    pub fs_col_config: &'static str,
    pub fs_empty_rules: &'static str,
    pub fs_hint_priority: &'static str,

    // About tab
    pub about_tagline: &'static str,
    pub about_version: &'static str,
    pub about_description: &'static str,
    pub about_features_title: &'static str,
    pub about_features: &'static [&'static str],
    pub about_shortcuts_title: &'static str,
    pub about_shortcuts: &'static [&'static str],
    pub about_tech_title: &'static str,

    // Notices
    pub notice_apply_only: &'static str,
    pub notice_reset_default: &'static str,
    pub notice_empty_path: &'static str,
}

impl Strings {
    pub fn connected_gamepads(&self, locale: Locale, count: usize) -> String {
        match locale {
            Locale::ZhCn => format!("{count} 个手柄已连接"),
            Locale::JaJp => format!("{count} 台のコントローラー接続中"),
            Locale::EnUs => {
                if count == 1 {
                    "1 gamepad connected".to_string()
                } else {
                    format!("{count} gamepads connected")
                }
            }
        }
    }

    pub fn using_global_deadzone(&self, locale: Locale, dz: f32) -> String {
        match locale {
            Locale::ZhCn => format!("使用全局默认 ({dz:.2})"),
            Locale::JaJp => format!("グローバル既定値 ({dz:.2})"),
            Locale::EnUs => format!("Using global default ({dz:.2})"),
        }
    }

    pub fn notice_loaded(&self, locale: Locale, path: &str) -> String {
        match locale {
            Locale::ZhCn => format!("已加载配置文件：{path}"),
            Locale::JaJp => format!("設定ファイルを読み込みました：{path}"),
            Locale::EnUs => format!("Loaded config: {path}"),
        }
    }

    pub fn notice_missing_default(&self, locale: Locale, path: &str) -> String {
        match locale {
            Locale::ZhCn => format!("未找到 {path}，已加载默认配置（点击“保存并应用”即可创建文件）"),
            Locale::JaJp => format!("{path} が見つからないため既定設定を読み込みました（「保存して適用」で作成できます）"),
            Locale::EnUs => format!("{path} not found; loaded defaults (click \"Save & Apply\" to create it)"),
        }
    }

    pub fn notice_load_fallback(&self, locale: Locale, err: &str) -> String {
        match locale {
            Locale::ZhCn => format!("读取配置失败，已改用默认配置：{err}"),
            Locale::JaJp => format!("設定の読み込みに失敗したため既定設定を使用します：{err}"),
            Locale::EnUs => format!("Failed to read config; using defaults: {err}"),
        }
    }

    pub fn notice_captured(&self, locale: Locale, action: &str) -> String {
        match locale {
            Locale::ZhCn => format!("已录制：{action}（点击“应用”或“保存并应用”生效）"),
            Locale::JaJp => format!("登録しました：{action}（「適用」または「保存して適用」で反映）"),
            Locale::EnUs => format!("Captured: {action} (click \"Apply\" or \"Save & Apply\" to activate)"),
        }
    }

    pub fn notice_saved_applied(&self, locale: Locale, path: &str) -> String {
        match locale {
            Locale::ZhCn => format!("已保存至 {path} 并实时应用"),
            Locale::JaJp => format!("{path} に保存して適用しました"),
            Locale::EnUs => format!("Saved to {path} and applied"),
        }
    }

    pub fn notice_reloaded(&self, locale: Locale, path: &str) -> String {
        match locale {
            Locale::ZhCn => format!("已重新加载 {path}"),
            Locale::JaJp => format!("{path} を再読み込みしました"),
            Locale::EnUs => format!("Reloaded {path}"),
        }
    }

    pub fn notice_validation_error(&self, locale: Locale, err: &str) -> String {
        match locale {
            Locale::ZhCn => format!("配置校验失败：{err}"),
            Locale::JaJp => format!("設定の検証エラー：{err}"),
            Locale::EnUs => format!("Validation error: {err}"),
        }
    }

    pub fn notice_save_error(&self, locale: Locale, err: &str) -> String {
        match locale {
            Locale::ZhCn => format!("保存失败：{err}"),
            Locale::JaJp => format!("保存に失敗しました：{err}"),
            Locale::EnUs => format!("Save failed: {err}"),
        }
    }

    pub fn notice_load_error(&self, locale: Locale, err: &str) -> String {
        match locale {
            Locale::ZhCn => format!("加载失败：{err}"),
            Locale::JaJp => format!("読み込みに失敗しました：{err}"),
            Locale::EnUs => format!("Load failed: {err}"),
        }
    }
}

static ZH_CN: Strings = Strings {
    app_subtitle: "手柄键鼠映射工具",
    status_error: "引擎错误",
    status_capturing: "录制按键中...",
    status_running: "映射中",
    status_paused: "已暂停",
    no_gamepad: "未检测到手柄",
    btn_pause: "⏸ 暂停映射",
    btn_start: "▶ 开始映射",

    label_config_file: "按键配置：",
    btn_load: "加载",
    btn_apply: "应用",
    btn_save_apply: "保存并应用",
    btn_reset_default: "重置默认",
    menu_builtin_profiles: "内置方案 ▾",
    profile_desktop_label: "Desktop（通用键鼠操作）",
    profile_navigation_label: "Navigation（焦点导航 / Game Bar 风格）",
    profile_disabled_label: "Disabled（停止映射，交还原生手柄）",
    badge_unsaved: "● 未保存",

    tab_buttons: "按键映射",
    tab_sticks: "摇杆设置",
    tab_general: "常规与扳机",
    tab_fast_switch: "自动切换",
    tab_toml: "TOML 预览",
    tab_preferences: "偏好设置",
    tab_about: "关于",

    buttons_hint: "点击按键框后，直接按下键盘（含组合键）、鼠标按键或滚轮即可设置；也可点击 ✎ 手动输入或从“常用 ▾”选择。",
    group_face: "功能键 (Face Buttons)",
    group_triggers: "肩键与扳机 (Shoulders & Triggers)",
    group_dpad: "方向键 (D-Pad)",
    group_menu_sticks: "菜单与摇杆按压 (Menu & Sticks)",
    capture_prompt: "请按下按键 / 鼠标 / 滚轮...",
    capture_prompt_short: "请按下按键...",
    click_to_bind: "点击后按下按键设置...",
    click_to_bind_short: "点击设置...",
    click_to_bind_tooltip: "点击后直接按下键盘、鼠标按键或滚轮进行绑定",
    manual_input_hint: "输入动作，例如 key:space",
    btn_cancel: "取消",
    btn_done: "完成",
    tooltip_manual_edit: "手动输入文本",
    menu_presets: "常用 ▾",
    preset_clear: "清除绑定",

    qa_mouse_left: "鼠标左键 (mouse:left)",
    qa_mouse_right: "鼠标右键 (mouse:right)",
    qa_mouse_middle: "鼠标中键 (mouse:middle)",
    qa_mouse_back: "鼠标侧键返回 (mouse:back)",
    qa_mouse_forward: "鼠标侧键前进 (mouse:forward)",
    qa_scroll_up: "滚轮向上 (scroll:up)",
    qa_scroll_down: "滚轮向下 (scroll:down)",
    qa_scroll_left: "横向滚轮左 (scroll:left)",
    qa_scroll_right: "横向滚轮右 (scroll:right)",
    qa_space: "空格键 (key:space)",
    qa_enter: "回车键 (key:enter)",
    qa_esc: "Esc 键 (key:esc)",
    qa_shift: "Shift (key:shift)",
    qa_ctrl: "Ctrl (key:ctrl)",
    qa_tab: "Tab (key:tab)",
    qa_alt_tab: "Alt+Tab (combo:alt+tab)",
    qa_copy: "复制 (combo:ctrl+c)",
    qa_paste: "粘贴 (combo:ctrl+v)",

    left_stick_title: "左摇杆 (Left Stick)",
    right_stick_title: "右摇杆 (Right Stick)",
    label_mode: "模式：",
    mode_none: "停用 (None)",
    mode_keys: "键盘方向 (Keys)",
    mode_mouse: "鼠标移动 (Mouse)",
    mode_scroll: "鼠标滚轮 (Scroll)",
    stick_disabled_hint: "此摇杆当前已停用。",
    checkbox_custom_deadzone: "自定义死区",
    dir_up: "上 (Up)：",
    dir_down: "下 (Down)：",
    dir_left: "左 (Left)：",
    dir_right: "右 (Right)：",
    label_sensitivity: "灵敏度：",
    label_curve: "响应曲线：",
    checkbox_invert_x: "反转 X 轴",
    checkbox_invert_y: "反转 Y 轴",
    label_scroll_speed: "滚动速度：",
    checkbox_invert_h: "反转水平",
    checkbox_invert_v: "反转垂直",

    label_poll_rate: "轮询频率 (Poll Rate Hz)：",
    label_default_deadzone: "全局默认死区 (Deadzone)：",
    label_trigger_threshold: "模拟扳机触发阈值 (Trigger)：",
    label_target_gamepad: "目标手柄：",
    all_gamepads: "所有已连接的手柄",
    label_log_events: "终端事件调试输出：",
    checkbox_log_events: "启用 log_events",
    section_detected_gamepads: "已检测到的手柄",
    no_gamepads_detected: "尚未检测到手柄，请插入或开启控制器。",
    badge_connected: "已连接",
    badge_disconnected: "已断开",
    section_live_events: "实时事件监控",
    no_events_yet: "暂无事件记录（按下手柄按键或移动摇杆即可在此查看）",

    toml_preview_title: "实时生成的 TOML 配置预览：",
    btn_copy_toml: "复制 TOML",
    notice_copied_toml: "已复制 TOML 到剪贴板",

    pref_title: "偏好设置",
    pref_subtitle: "调整界面语言、外观主题与交互行为。",
    pref_language: "界面语言 (Language)：",
    pref_theme: "外观主题 (Theme)：",
    theme_dark: "深色 (Dark)",
    theme_light: "浅色 (Light)",
    pref_ui_scale: "界面缩放 (UI Scale)：",
    pref_auto_start: "启动行为：",
    pref_auto_start_desc: "启动 petit 时自动开始映射",
    pref_side_wheel: "侧滚轮适配：",
    pref_side_wheel_desc: "允许使用鼠标横向侧滚轮上下滚动界面",
    pref_remember_path: "记住配置路径：",
    pref_remember_path_desc: "下次启动时自动加载上次使用的按键配置文件路径",
    pref_app_config_path: "应用配置文件：",
    pref_btn_reset: "恢复默认偏好",
    pref_save_hint: "偏好设置独立保存在应用配置文件中（修改后自动保存），不会混入按键映射 TOML。",

    fs_title: "模式快速切换 (Mode Fast Switch)",
    fs_subtitle: "自动检测当前前台应用，按规则毫秒级切换对应的按键映射 TOML；无匹配时自动切回默认配置。",
    fs_enable: "启用前台应用自动切换",
    fs_active_profile: "当前生效配置：",
    fs_default_profile: "默认配置",
    fs_last_app: "最近检测到的前台应用：",
    fs_no_app_yet: "暂无（切换到其他应用窗口即可在此显示进程名与标题）",
    fs_btn_add_rule: "+ 新增规则",
    fs_btn_add_from_last: "+ 从最近应用创建规则",
    fs_col_name: "规则名称",
    fs_col_process: "进程名 (如 chrome.exe)",
    fs_col_title: "标题包含 (可选)",
    fs_col_config: "映射配置文件 (.toml)",
    fs_empty_rules: "尚未添加任何切换规则。点击上方“+ 新增规则”或先切到目标软件再点“+ 从最近应用创建规则”。",
    fs_hint_priority: "规则按从上到下的顺序匹配（第一条命中的规则生效），修改后自动保存并立即生效。",

    about_tagline: "轻量、快速、基于 TOML 配置的手柄到键鼠映射工具。",
    about_version: "版本",
    about_description: "petit 使用 Rust 编写，支持实时热重载配置、点击录制快捷键、摇杆模拟鼠标/键盘/滚轮，并可在后台稳定运行。",
    about_features_title: "主要特性",
    about_features: &[
        "纯文本 TOML 配置，易于备份、分享与版本管理",
        "点击绑定框即可录制键盘单键、组合键、鼠标按键与滚轮",
        "支持摇杆死区、响应曲线与亚像素平滑鼠标移动",
        "支持 GUI 界面与 --headless 命令行模式",
    ],
    about_shortcuts_title: "快速使用提示",
    about_shortcuts: &[
        "点击任意按键框 → 直接按下键盘 / 鼠标 / 滚轮完成绑定",
        "录制状态下按 Esc 或点击“取消”可退出录制",
        "点击 ✎ 可手动编辑高级动作（如 text:hello 或 scroll:up:3）",
    ],
    about_tech_title: "技术栈",

    notice_apply_only: "已实时应用配置（尚未写入文件）",
    notice_reset_default: "已重置为默认配置（点击“应用”或“保存并应用”生效）",
    notice_empty_path: "请先输入有效的配置文件路径",
};

static JA_JP: Strings = Strings {
    app_subtitle: "ゲームパッド→キー＆マウスマッパー",
    status_error: "エンジンエラー",
    status_capturing: "キー入力待ち...",
    status_running: "マッピング中",
    status_paused: "一時停止中",
    no_gamepad: "コントローラー未検出",
    btn_pause: "⏸ 一時停止",
    btn_start: "▶ 開始",

    label_config_file: "キー設定：",
    btn_load: "読み込み",
    btn_apply: "適用",
    btn_save_apply: "保存して適用",
    btn_reset_default: "既定に戻す",
    menu_builtin_profiles: "内蔵プロファイル ▾",
    profile_desktop_label: "Desktop（汎用マウス＆キーボード）",
    profile_navigation_label: "Navigation（フォーカス移動 / Game Bar 風）",
    profile_disabled_label: "Disabled（マッピング停止・ネイティブ入力）",
    badge_unsaved: "● 未保存",

    tab_buttons: "ボタン設定",
    tab_sticks: "スティック設定",
    tab_general: "一般・トリガー",
    tab_fast_switch: "自動切替",
    tab_toml: "TOML プレビュー",
    tab_preferences: "環境設定",
    tab_about: "このアプリについて",

    buttons_hint: "枠をクリックしてキーボード（ショートカット可）、マウスボタン、またはホイールを押すと設定できます。✎ で手入力や「プリセット ▾」も利用可能です。",
    group_face: "フェイスボタン (Face Buttons)",
    group_triggers: "ショルダー・トリガー (Shoulders & Triggers)",
    group_dpad: "十字キー (D-Pad)",
    group_menu_sticks: "メニュー・スティック押込み (Menu & Sticks)",
    capture_prompt: "キー / マウス / ホイールを押してください...",
    capture_prompt_short: "キーを押してください...",
    click_to_bind: "クリックしてキーを設定...",
    click_to_bind_short: "クリックして設定...",
    click_to_bind_tooltip: "クリック後、キーボード・マウス・ホイール入力で直接割り当て",
    manual_input_hint: "アクションを入力（例: key:space）",
    btn_cancel: "キャンセル",
    btn_done: "完了",
    tooltip_manual_edit: "テキストを手動編集",
    menu_presets: "プリセット ▾",
    preset_clear: "割り当てを解除",

    qa_mouse_left: "左クリック (mouse:left)",
    qa_mouse_right: "右クリック (mouse:right)",
    qa_mouse_middle: "中クリック (mouse:middle)",
    qa_mouse_back: "戻るボタン (mouse:back)",
    qa_mouse_forward: "進むボタン (mouse:forward)",
    qa_scroll_up: "上スクロール (scroll:up)",
    qa_scroll_down: "下スクロール (scroll:down)",
    qa_scroll_left: "左スクロール (scroll:left)",
    qa_scroll_right: "右スクロール (scroll:right)",
    qa_space: "Space (key:space)",
    qa_enter: "Enter (key:enter)",
    qa_esc: "Esc (key:esc)",
    qa_shift: "Shift (key:shift)",
    qa_ctrl: "Ctrl (key:ctrl)",
    qa_tab: "Tab (key:tab)",
    qa_alt_tab: "Alt+Tab (combo:alt+tab)",
    qa_copy: "コピー (combo:ctrl+c)",
    qa_paste: "貼り付け (combo:ctrl+v)",

    left_stick_title: "左スティック (Left Stick)",
    right_stick_title: "右スティック (Right Stick)",
    label_mode: "モード：",
    mode_none: "無効 (None)",
    mode_keys: "キーボード (Keys)",
    mode_mouse: "マウス移動 (Mouse)",
    mode_scroll: "スクロール (Scroll)",
    stick_disabled_hint: "このスティックは無効になっています。",
    checkbox_custom_deadzone: "カスタムデッドゾーン",
    dir_up: "上 (Up)：",
    dir_down: "下 (Down)：",
    dir_left: "左 (Left)：",
    dir_right: "右 (Right)：",
    label_sensitivity: "感度：",
    label_curve: "カーブ指数：",
    checkbox_invert_x: "X 軸を反転",
    checkbox_invert_y: "Y 軸を反転",
    label_scroll_speed: "スクロール速度：",
    checkbox_invert_h: "水平を反転",
    checkbox_invert_v: "垂直を反転",

    label_poll_rate: "ポーリングレート (Hz)：",
    label_default_deadzone: "既定デッドゾーン：",
    label_trigger_threshold: "アナログトリガー閾値：",
    label_target_gamepad: "対象コントローラー：",
    all_gamepads: "接続中のすべて",
    label_log_events: "コンソールログ出力：",
    checkbox_log_events: "log_events を有効にする",
    section_detected_gamepads: "検出されたコントローラー",
    no_gamepads_detected: "コントローラーが見つかりません。接続して電源を入れてください。",
    badge_connected: "接続中",
    badge_disconnected: "切断",
    section_live_events: "ライブイベントモニター",
    no_events_yet: "イベントはまだありません（ボタンやスティックを操作すると表示されます）",

    toml_preview_title: "生成された TOML 設定プレビュー：",
    btn_copy_toml: "TOML をコピー",
    notice_copied_toml: "TOML をクリップボードにコピーしました",

    pref_title: "環境設定 (Preferences)",
    pref_subtitle: "表示言語、テーマ、および GUI の操作動作を設定します。",
    pref_language: "表示言語 (Language)：",
    pref_theme: "テーマ (Theme)：",
    theme_dark: "ダーク (Dark)",
    theme_light: "ライト (Light)",
    pref_ui_scale: "UI スケール：",
    pref_auto_start: "起動時の動作：",
    pref_auto_start_desc: "petit の起動時に自動でマッピングを開始する",
    pref_side_wheel: "サイドホイール対応：",
    pref_side_wheel_desc: "マウスの横スクロールホイールで画面を縦スクロールする",
    pref_remember_path: "設定パスを記憶：",
    pref_remember_path_desc: "次回起動時に前回使用したキー設定パスを自動で読み込む",
    pref_app_config_path: "アプリ設定ファイル：",
    pref_btn_reset: "環境設定をリセット",
    pref_save_hint: "環境設定はキー設定 TOML とは別にアプリ設定ファイルへ自動保存されます。",

    fs_title: "モード高速切替 (Mode Fast Switch)",
    fs_subtitle: "前面のウィンドウを自動検出し、ルールに一致するキー設定 TOML へ即座に切り替えます。一致しない場合は既定設定に戻ります。",
    fs_enable: "前面アプリによる自動切替を有効にする",
    fs_active_profile: "現在のプロファイル：",
    fs_default_profile: "既定プロファイル",
    fs_last_app: "直近で検出した前面アプリ：",
    fs_no_app_yet: "なし（他のアプリに切り替えるとプロセス名とタイトルが表示されます）",
    fs_btn_add_rule: "+ ルールを追加",
    fs_btn_add_from_last: "+ 直近アプリから追加",
    fs_col_name: "ルール名",
    fs_col_process: "プロセス名 (例: chrome.exe)",
    fs_col_title: "タイトルに含む (任意)",
    fs_col_config: "キー設定ファイル (.toml)",
    fs_empty_rules: "切替ルールがまだありません。「+ ルールを追加」または対象アプリを開いて「+ 直近アプリから追加」を押してください。",
    fs_hint_priority: "ルールは上から順に評価され、最初に一致したものが適用されます（変更は自動保存・即時反映）。",

    about_tagline: "軽量・高速な TOML 設定ベースのゲームパッド→キーボード＆マウスマッパー。",
    about_version: "バージョン",
    about_description: "petit は Rust で開発されており、設定のホットリロード、ワンクリックでのキー登録、スティックによる滑らかなマウス／スクロール操作に対応しています。",
    about_features_title: "主な機能",
    about_features: &[
        "人間が読み書きしやすい TOML 設定ファイル",
        "クリックして押すだけで単キー・ショートカット・マウス・ホイールを登録",
        "デッドゾーン・応答カーブ・サブピクセル補間による滑らかなマウス移動",
        "GUI モードおよび --headless CLI モードの両対応",
    ],
    about_shortcuts_title: "使い方のヒント",
    about_shortcuts: &[
        "割り当て枠をクリック → キーボード／マウス／ホイールを押すだけで登録",
        "入力待ち中に Esc または「キャンセル」で中止",
        "✎ ボタンから text:hello や scroll:up:3 などの高度な指定も可能",
    ],
    about_tech_title: "使用技術",

    notice_apply_only: "設定を即時適用しました（ファイル未保存）",
    notice_reset_default: "既定設定にリセットしました（「適用」または「保存して適用」で反映）",
    notice_empty_path: "有効な設定ファイルパスを入力してください",
};

static EN_US: Strings = Strings {
    app_subtitle: "Gamepad to Keyboard & Mouse Mapper",
    status_error: "Engine Error",
    status_capturing: "Listening for input...",
    status_running: "Running",
    status_paused: "Paused",
    no_gamepad: "No gamepad detected",
    btn_pause: "⏸ Pause",
    btn_start: "▶ Start",

    label_config_file: "Keymap:",
    btn_load: "Load",
    btn_apply: "Apply",
    btn_save_apply: "Save & Apply",
    btn_reset_default: "Reset Default",
    menu_builtin_profiles: "Profiles ▾",
    profile_desktop_label: "Desktop (General Mouse & Keyboard)",
    profile_navigation_label: "Navigation (Game Bar Focus Nav)",
    profile_disabled_label: "Disabled (Pass-through Native Gamepad)",
    badge_unsaved: "● Unsaved",

    tab_buttons: "Buttons",
    tab_sticks: "Sticks",
    tab_general: "General & Triggers",
    tab_fast_switch: "Fast Switch",
    tab_toml: "TOML Preview",
    tab_preferences: "Preferences",
    tab_about: "About",

    buttons_hint: "Click any binding box and press a key, combo, mouse button, or scroll wheel to assign. Click ✎ for manual text or choose from Presets.",
    group_face: "Face Buttons",
    group_triggers: "Shoulders & Triggers",
    group_dpad: "D-Pad",
    group_menu_sticks: "Menu & Stick Clicks",
    capture_prompt: "Press key / mouse / scroll...",
    capture_prompt_short: "Press input...",
    click_to_bind: "Click to record binding...",
    click_to_bind_short: "Click to set...",
    click_to_bind_tooltip: "Click and press any keyboard key, combo, mouse button, or wheel",
    manual_input_hint: "Action, e.g. key:space",
    btn_cancel: "Cancel",
    btn_done: "Done",
    tooltip_manual_edit: "Edit text manually",
    menu_presets: "Presets ▾",
    preset_clear: "Clear binding",

    qa_mouse_left: "Left Click (mouse:left)",
    qa_mouse_right: "Right Click (mouse:right)",
    qa_mouse_middle: "Middle Click (mouse:middle)",
    qa_mouse_back: "Mouse Back (mouse:back)",
    qa_mouse_forward: "Mouse Forward (mouse:forward)",
    qa_scroll_up: "Scroll Up (scroll:up)",
    qa_scroll_down: "Scroll Down (scroll:down)",
    qa_scroll_left: "Scroll Left (scroll:left)",
    qa_scroll_right: "Scroll Right (scroll:right)",
    qa_space: "Space (key:space)",
    qa_enter: "Enter (key:enter)",
    qa_esc: "Escape (key:esc)",
    qa_shift: "Shift (key:shift)",
    qa_ctrl: "Ctrl (key:ctrl)",
    qa_tab: "Tab (key:tab)",
    qa_alt_tab: "Alt+Tab (combo:alt+tab)",
    qa_copy: "Copy (combo:ctrl+c)",
    qa_paste: "Paste (combo:ctrl+v)",

    left_stick_title: "Left Stick",
    right_stick_title: "Right Stick",
    label_mode: "Mode:",
    mode_none: "Disabled (None)",
    mode_keys: "Keyboard (Keys)",
    mode_mouse: "Mouse Cursor (Mouse)",
    mode_scroll: "Scroll Wheel (Scroll)",
    stick_disabled_hint: "This stick is currently disabled.",
    checkbox_custom_deadzone: "Custom deadzone",
    dir_up: "Up:",
    dir_down: "Down:",
    dir_left: "Left:",
    dir_right: "Right:",
    label_sensitivity: "Sensitivity:",
    label_curve: "Response curve:",
    checkbox_invert_x: "Invert X",
    checkbox_invert_y: "Invert Y",
    label_scroll_speed: "Scroll speed:",
    checkbox_invert_h: "Invert horizontal",
    checkbox_invert_v: "Invert vertical",

    label_poll_rate: "Poll Rate (Hz):",
    label_default_deadzone: "Default Deadzone:",
    label_trigger_threshold: "Analog Trigger Threshold:",
    label_target_gamepad: "Target Gamepad:",
    all_gamepads: "All connected gamepads",
    label_log_events: "Console event logging:",
    checkbox_log_events: "Enable log_events",
    section_detected_gamepads: "Detected Gamepads",
    no_gamepads_detected: "No gamepads detected. Connect or turn on your controller.",
    badge_connected: "Connected",
    badge_disconnected: "Disconnected",
    section_live_events: "Live Event Monitor",
    no_events_yet: "No events yet (press a gamepad button or move a stick to inspect)",

    toml_preview_title: "Live generated TOML configuration:",
    btn_copy_toml: "Copy TOML",
    notice_copied_toml: "Copied TOML to clipboard",

    pref_title: "Preferences",
    pref_subtitle: "Customize display language, theme, and interface behavior.",
    pref_language: "Language:",
    pref_theme: "Theme:",
    theme_dark: "Dark",
    theme_light: "Light",
    pref_ui_scale: "UI Scale:",
    pref_auto_start: "On launch:",
    pref_auto_start_desc: "Start gamepad mapping automatically when petit opens",
    pref_side_wheel: "Side scroll wheel:",
    pref_side_wheel_desc: "Scroll GUI panels vertically using a horizontal thumb wheel",
    pref_remember_path: "Remember path:",
    pref_remember_path_desc: "Auto-load the last used keymap file path on next launch",
    pref_app_config_path: "App config file:",
    pref_btn_reset: "Reset Preferences",
    pref_save_hint: "Preferences are auto-saved separately in the app config file and kept out of keymap TOML files.",

    fs_title: "Mode Fast Switch",
    fs_subtitle: "Automatically detect the foreground application and instantly switch to a matching keymap TOML. Falls back to the default profile when unmatched.",
    fs_enable: "Enable automatic foreground-app profile switching",
    fs_active_profile: "Active profile:",
    fs_default_profile: "Default profile",
    fs_last_app: "Last detected foreground app:",
    fs_no_app_yet: "None yet (focus another app window to see its process name & title here)",
    fs_btn_add_rule: "+ Add Rule",
    fs_btn_add_from_last: "+ Add from Last App",
    fs_col_name: "Rule Name",
    fs_col_process: "Process (e.g. chrome.exe)",
    fs_col_title: "Title Contains (optional)",
    fs_col_config: "Keymap File (.toml)",
    fs_empty_rules: "No switch rules yet. Click \"+ Add Rule\" or focus a target app and click \"+ Add from Last App\".",
    fs_hint_priority: "Rules are evaluated top-to-bottom (first match wins). Changes auto-save and take effect immediately.",

    about_tagline: "A lightweight, fast, TOML-configured gamepad to keyboard & mouse mapper.",
    about_version: "Version",
    about_description: "Built in Rust, petit supports live config hot-reloading, click-to-record shortcuts, smooth subpixel mouse control, and reliable background mapping.",
    about_features_title: "Highlights",
    about_features: &[
        "Human-friendly TOML configuration files",
        "Click-to-capture recorder for keys, combos, mouse buttons, and scroll wheels",
        "Radial deadzone, response curve, and subpixel accumulator for smooth cursor aim",
        "Both native GUI and --headless CLI modes",
    ],
    about_shortcuts_title: "Quick Tips",
    about_shortcuts: &[
        "Click any binding slot → press any key, combo, mouse button, or scroll wheel",
        "Press Esc or click Cancel to abort recording",
        "Click ✎ to manually type advanced actions like text:hello or scroll:up:3",
    ],
    about_tech_title: "Built With",

    notice_apply_only: "Applied live (not saved to disk yet)",
    notice_reset_default: "Reset to defaults (click \"Apply\" or \"Save & Apply\" to activate)",
    notice_empty_path: "Please enter a valid config file path",
};
