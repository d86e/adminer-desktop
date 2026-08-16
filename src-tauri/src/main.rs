use tauri::{menu::{Menu, MenuItem, PredefinedMenuItem, Submenu}, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_shell::{process::CommandEvent, ShellExt};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let handle = app.handle().clone();

            // ==========================================
            // 1. 构建 Mac 规范的顶部菜单栏
            // ==========================================
            // 创建“新建窗口”按钮，绑定快捷键 Cmd+N
            let new_win_item = MenuItem::with_id(
                &handle, 
                "new_window", 
                "新建窗口", 
                true, 
                Some("CmdOrCtrl+N")
            )?;

            // 创建精美的系统分割线
            let separator = PredefinedMenuItem::separator(&handle)?;

            // 创建官方预设的“退出程序”按钮，自动绑定 Cmd+Q 并优雅注销子进程
            let quit_item = PredefinedMenuItem::quit(&handle, Some("退出"))?;

            // 将所有按钮按顺序塞进“文件”子菜单里（Mac 必须套这一层 Submenu）
            let file_submenu = Submenu::with_items(
                &handle, 
                "文件", 
                true, 
                &[&new_win_item, &separator, &quit_item]
            )?;

            // 将子菜单挂载到整个应用顶层
            let menu = Menu::with_items(&handle, &[&file_submenu])?;
            app.set_menu(menu)?;

            // ==========================================
            // 2. 监听自定义菜单点击事件（实现多开窗口）
            // ==========================================
            app.on_menu_event(move |app_handle, event| {
                if event.id() == "new_window" {
                    // 生成唯一的时间戳标签，防止多开窗口时因重名导致崩溃
                    let win_label = format!("window_{}", tauri::async_runtime::block_on(async {
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_millis()
                    }));

                    // 弹出全新的、完全独立内存会话的 Adminer 窗口
                    let _ = WebviewWindowBuilder::new(
                        app_handle,
                        &win_label,
                        WebviewUrl::App("http://localhost:45976".parse().unwrap()),
                    )
                    .title("Adminer Desktop")
                    .inner_size(1440.0, 900.0)
                    .build();
                }
            });

            // ==========================================
            // 3. 后台启动 PHP 服务（开发/打包环境智能隔离 + 守护）
            // ==========================================
            if cfg!(dev) {
                // 💡 开发阶段：tauri.conf.json 里的 beforeDevCommand 已经启动了 PHP 监听 45976 端口
                // 此时 Rust 绝对不能重复启动导致端口冲突，这里直接打印提示并跳过
                println!("【Tauri 日志】开发模式：PHP 服务已由前置命令完美托管，Rust 守护线程已跳过，防止端口冲突。");
            } else {
                // 📦 正式打包后：没有前置命令托管了，必须由 Rust 全权负责启动与自动复活机制
                let resource_path = app.path().resource_dir().unwrap().join("php-app");
                
                tauri::async_runtime::spawn(async move {
                    loop {
                        // 生成一个全新的 PHP 进程实例
                        let spawn_result = handle.shell()
                            .sidecar("php")
                            .expect("Failed to create php sidecar")
                            .args(["-S", "localhost:45976", "-t"])
                            .arg(&resource_path)
                            .spawn();

                        match spawn_result {
                            Ok((mut rx, _child)) => {
                                // 监听进程退出状态
                                while let Some(event) = rx.recv().await {
                                    match event {
                                        CommandEvent::Stderr(line) => {
                                            let err_msg = String::from_utf8_lossy(&line);
                                            eprintln!("【PHP 内部报错】: {}", err_msg.trim());
                                        }
                                        CommandEvent::Terminated(payload) => {
                                            eprintln!("警告：内嵌 PHP 服务意外断开，退出码: {:?}，准备在 1 秒后自动复活...", payload.code);
                                            break; // 打破内层循环，进入 1 秒后的外层重启
                                        }
                                        _ => {} 
                                    }
                                }
                            }
                            Err(e) => {
                                eprintln!("错误：未能成功拉起 PHP 服务: {:?}", e);
                            }
                        }

                        // 睡眠 1 秒钟再进入下一次循环，防止无限极速重启把 Mac 的 CPU 飙满
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    }
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
