pub fn covered() -> u8 {
    1
}

pub fn uncovered() -> u8 {
    2
}

#[cfg(test)]
mod tests {
    #[test]
    fn covers_one() {
        assert_eq!(super::covered(), 1);
    }
}
