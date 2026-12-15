// Windows 출시본에서 콘솔 창이 뜨지 않게 한다. 지우지 않는다.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    calcifer_app_lib::run()
}
