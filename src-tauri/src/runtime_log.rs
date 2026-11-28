#[macro_export]
macro_rules! runtime_info {
    ($($arg:tt)*) => {
        log::info!($($arg)*);
    };
}

#[macro_export]
macro_rules! runtime_warn {
    ($($arg:tt)*) => {
        log::warn!($($arg)*);
    };
}

#[macro_export]
macro_rules! runtime_error {
    ($($arg:tt)*) => {
        log::error!($($arg)*);
    };
}

#[macro_export]
macro_rules! runtime_log {
    ($($arg:tt)*) => {
        $crate::runtime_info!($($arg)*);
    };
}
