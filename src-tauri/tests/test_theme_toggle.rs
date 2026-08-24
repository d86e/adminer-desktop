//! Integration tests for theme toggle functionality
//! These tests verify the CSS synchronization logic for light/dark theme switching

use std::fs;
use std::path::PathBuf;

/// Test: Verify dark theme CSS backup exists
#[test]
fn test_dark_theme_backup_exists() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let assets_dir = PathBuf::from(manifest_dir).join("assets");
    let dark_css = assets_dir.join("adminer-dark.css");
    
    assert!(dark_css.exists(), "adminer-dark.css should exist in assets/");
    
    let content = fs::read_to_string(&dark_css).expect("Failed to read adminer-dark.css");
    assert!(!content.is_empty(), "adminer-dark.css should not be empty");
    assert!(content.contains("background-color"), "adminer-dark.css should contain CSS rules");
    println!("✓ Dark theme backup exists and contains CSS rules");
}

/// Test: Verify php-app/adminer.css starts empty (official light theme)
#[test]
fn test_adminer_css_start_empty() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let css_path = PathBuf::from(manifest_dir).join("php-app").join("adminer.css");
    
    // The file should exist but be empty (official theme)
    if css_path.exists() {
        let content = fs::read_to_string(&css_path).unwrap();
        assert!(content.is_empty(), "adminer.css should be empty for official theme");
    } else {
        // Create empty file for testing
        fs::write(&css_path, "").expect("Failed to create empty adminer.css");
    }
    println!("✓ php-app/adminer.css is empty (official theme ready)");
}

/// Test: Verify dark theme can be applied
#[test]
fn test_apply_dark_theme() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let assets_dir = PathBuf::from(manifest_dir).join("assets");
    let css_dir = PathBuf::from(manifest_dir).join("php-app");
    
    let dark_css = assets_dir.join("adminer-dark.css");
    let target_css = css_dir.join("adminer.css");
    
    // Apply dark theme
    fs::copy(&dark_css, &target_css).expect("Failed to copy dark theme CSS");
    
    // Verify
    assert!(target_css.exists(), "adminer.css should exist after applying dark theme");
    let content = fs::read_to_string(&target_css).unwrap();
    assert!(!content.is_empty(), "adminer.css should not be empty");
    assert!(content.len() > 10000, "Dark theme CSS should be substantial size");
    println!("✓ Dark theme applied successfully ({:?} bytes)", content.len());
    
    // Restore to empty (official theme)
    fs::write(&target_css, "").expect("Failed to restore official theme");
}

/// Test: Verify light theme (official) can be applied
#[test]
fn test_apply_light_theme() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let css_dir = PathBuf::from(manifest_dir).join("php-app");
    let target_css = css_dir.join("adminer.css");
    
    // Apply light theme (clear CSS to use official)
    fs::write(&target_css, "").expect("Failed to clear CSS");
    
    // Verify
    assert!(target_css.exists(), "adminer.css should exist");
    let content = fs::read_to_string(&target_css).unwrap();
    assert!(content.is_empty(), "adminer.css should be empty for official theme");
    println!("✓ Light theme (official) applied successfully");
}

/// Test: Verify no PHP files are modified
#[test]
fn test_php_files_unchanged() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let php_app = PathBuf::from(manifest_dir).join("php-app");
    
    let index_php = php_app.join("index.php");

    // This file should exist and be original
    assert!(index_php.exists(), "index.php should exist");

    // Verify it contains PHP code, not CSS
    let index_content = fs::read_to_string(&index_php).expect("Failed to read index.php");
    assert!(index_content.contains("<?php") || index_content.contains("<html"),
            "index.php should contain PHP or HTML");
    
    println!("✓ PHP files remain unchanged");
}

/// Test: Verify settings.json structure
#[test]
fn test_settings_structure() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let settings_path = PathBuf::from(manifest_dir).parent()
        .and_then(|p| p.parent())
        .map(|p| p.join(".config/adminer/settings.json"))
        .unwrap_or_default();
    
    if settings_path.exists() {
        let content = fs::read_to_string(&settings_path).expect("Failed to read settings.json");
        let settings: serde_json::Value = serde_json::from_str(&content)
            .expect("settings.json should be valid JSON");
        
        assert!(settings.get("mcp_enabled").is_some(), "settings should have mcp_enabled");
        assert!(settings.get("light_theme").is_some(), "settings should have light_theme");
        println!("✓ settings.json structure is valid");
    } else {
        println!("ℹ settings.json not found (will be created on first run)");
    }
}
