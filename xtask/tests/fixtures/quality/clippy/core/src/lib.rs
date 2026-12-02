pub fn is_empty(len: usize) -> bool {
    if len == 0 { true } else { false }
}

#[cfg(test)]
mod tests {
    #[test]
    fn empty() {
        assert!(super::is_empty(0));
        assert!(!super::is_empty(1));
    }
}
