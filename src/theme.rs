use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use anstyle::Style;


/// Global theme registry. OnceLock is used to ensure that the registry is only
/// initialized once
static THEME_REGISTRY: OnceLock<
    Mutex<HashMap<PlainThemeKey, HashMap<Element, Style>>>
> = OnceLock::new();

#[allow(dead_code)]
mod constants {
    use anstyle::Effects;
    use anstyle::Style;
    use anstyle::RgbColor as rgb;

    pub const Danger       : Style = rgb(255, 112, 91).on_default();
    pub const Dimmed       : Style = rgb(124, 122, 133).on_default();
    pub const OrangeGold   : Style = rgb(218, 165, 32).on_default();
    pub const FlagGreen    : Style = rgb(18, 199, 143).on_default();
    pub const Greenish     : Style = rgb(189, 147, 216).on_default();
    pub const Sunshine     : Style = rgb(236, 223, 50).on_default();
    pub const DimSunshine  : Style = rgb(110, 102, 0).on_default();
    pub const Pumpkin      : Style = rgb(255, 201, 54).on_default();   // more towards "goldenrod"
    pub const Cobalt       : Style = rgb(83, 200, 255).on_default();
    pub const Blueish      : Style = rgb(83, 200, 255).on_default();
    pub const Banner       : Style = rgb(100, 188, 255).on_default();
    pub const White        : Style = rgb(255, 255, 255).on_default();
    pub const Royal        : Style = rgb(197, 157, 255).on_default();
    pub const Eggshell     : Style = rgb(240, 234, 214).on_default();
    pub const Bold         : Style = Style::new().effects(Effects::BOLD);
    pub const Purple       : Style = rgb(175,157,255).on_default().effects(Effects::BOLD);
    pub const BrightBlue   : Style = rgb(0, 164, 255).on_default();
    pub const HotPink      : Style = rgb(255, 64, 235).on_default();
    pub const Canary       : Style = rgb(255, 231, 157).on_default();
    pub const BoldSunshine : Style = Sunshine.effects(Effects::BOLD);
}

pub use constants::*;

/// The default theme. The only default theme. No light mode supported yet
const DefaultThemeKey: &str = "default-dark";

/// Initialize the module using a caller-provided theme. Themes can not be changed
/// at runtime and are defined based on the original caller using `init_with_theme`
/// or `init` (which uses the default theme)
///
/// @param theme_key
/// string with a static lifetime to use as a theme key
///
/// @param theme_definition
/// a hashmap of elements -> style
///
/// @return void
// pub fn init_with_theme(theme_key: ThemeKey<'_>, theme_definition: ThemeDefinition) -> () {
//     ThemeColors.get_or_init(|| {
//         let created = Theme::new(theme_key);
//
//         if created.is_ok() {
//             return created.unwrap()
//         } else {
//             println!("Could not load theme, unable to continue");
//             panic!("Exiting");
//         }
//     });
//
//     add_theme(theme_key, theme_definition)
// }
/// Initialize the module using the default module theme. The theme cannot be
/// altered at runtime
///
/// @return `&'static str`
/// Returns the ThemeKey for the default theme
pub fn init() -> &'static str {
    let mut default_dark: ThemeDefinition = HashMap::new();

    default_dark.insert(Element::Headers, Purple);
    default_dark.insert(Element::ArgNames, OrangeGold);
    default_dark.insert(Element::Positional, Dimmed);
    default_dark.insert(Element::Divider, DimSunshine);
    default_dark.insert(Element::PositionalArgDescription, Cobalt);
    default_dark.insert(Element::Options, FlagGreen);
    default_dark.insert(Element::Executable, BrightBlue);

    default_dark.insert(Element::Default, Eggshell);
    default_dark.insert(Element::SummaryHeader, BoldSunshine);
    default_dark.insert(Element::SummaryText, Eggshell);

    add_theme(DefaultThemeKey, default_dark);

    DefaultThemeKey
}

static ThemeObjectDictionary: OnceLock<LockableThemeObjDictionary> = OnceLock::new();

/// Helper function to ensure the map is initialized before use. Without this,
/// key-value pairs could only be set once and then the map is effectively immutable
fn get_dictionary() -> &'static LockableThemeObjDictionary {
    ThemeObjectDictionary.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Return the current theme
///
/// If `theme` is called with a key that has not been registered already, it will
/// cause a panic as there's no recovery route
///
/// This will be used more than any other function defined here
pub fn theme(theme_key: ThemeKey<'_>) -> Arc<Theme> {
    // The read guard must be dropped before calling .write() below: RwLock can't be upgraded,
    // so requesting the write lock while this thread still holds a read lock deadlocks
    {
        let readonly_dictionary = get_dictionary().read().unwrap();

        if let Some(theme) = readonly_dictionary.get(theme_key) {
            // Clones pointer, not the data, meaning the same object is effectively returned
            return Arc::clone(theme);
        }
    }

    let mut readwrite_dictionary = get_dictionary().write().unwrap();
    let theme = Theme::new(theme_key);

    readwrite_dictionary.insert(theme_key.parse().unwrap(), Arc::from(theme.unwrap()));

    if let Some(created_theme) = readwrite_dictionary.get(theme_key) {
        // Clones pointer, not the data, meaning the same object is effectively returned
        return Arc::clone(created_theme);
    }

    panic!("Theme key did not resolve to a valid theme")
}

/// Add a theme to the registry.
///
/// Once a theme is registered, a new Theme object can be created with its color
/// scheme via Theme::new("theme_name")
pub fn add_theme(key: ThemeKey<'_>, colors: HashMap<Element, Style>) -> () {
    let theme = colors.clone();

    let mut registry = get_registry().lock().unwrap();
    registry.insert(key.parse().unwrap(), theme);
}
/// Visibility gets declared here on the struct, not on the implementation
#[derive(Clone)]
pub struct Theme {
    colors: HashMap<Element, Style>
}
/// "implementation" of a struct -- think of it as adding functions to the
/// struct that can then be used, but its not a class, and can not be
/// instantiated.
impl Theme {
    pub fn new(theme_name: ThemeKey<'_>) -> Result<Self, ThemeError> {
        let registry_mutex = get_registry();

        let registry = registry_mutex.lock().unwrap();

        let reg_colors: Result<&HashMap<Element, Style>, String> = registry.get(theme_name)
            .ok_or_else(|| format!("Theme '{:?}' not found", theme_name))
            .clone();

        if let Ok(borrowed_colors) = reg_colors {
            let colors = (* borrowed_colors).clone();
            Ok(Self { colors })
        }
        else {
            println!("ERROR: Theme '{:?}' not found", theme_name);
            Err(ThemeError::ThemeDoesNotExist)
        }
    }

    /// Read the color from a theme for a specific type of string within help text,
    /// i.e., getting the styles to apply to options
    ///
    /// Usage:
    /// let theme = Theme::new(ThemeType::Dark);
    /// let style = theme.get(Element::Options);  // Clean!
    pub fn get(&self, element: Element) -> Style {
        *self.colors.get(&element).unwrap_or(&self.colors[&Element::Default])
    }
}

/// Return the registry, initializing it if it has not been initialized yet. Contains
/// all registered themes
fn get_registry() -> &'static Mutex<HashMap<PlainThemeKey, HashMap<Element, Style>>> {
    THEME_REGISTRY.get_or_init(|| {
        let registry: HashMap<PlainThemeKey, HashMap<Element, Style>> = HashMap::new();
        Mutex::new(registry)
    })
}

// using an enum as the theme key required so much boilerplate and was awkward for
// consumers to use; it would work if all themes were internal-only, but when allowing
// a consumer to set a new theme and new theme name, it's better to use static str
pub type ThemeKey<'a> = &'a str;
pub type PlainThemeKey = String;

// a theme definition is a map of elements to styles, used to define a theme
pub type ThemeDefinition = HashMap<Element, Style>;

// contains a dictionary of created theme objects
pub type ThemeObjDictionary = HashMap<PlainThemeKey, Arc<Theme>>;
// wrapper type to use for the RwLock wrapped version of the type above
pub type LockableThemeObjDictionary = RwLock<ThemeObjDictionary>;

// enum for theme errors, exported so that the user can handle them if they wish
#[derive(Debug)]
pub enum ThemeError {
    ThemeDoesNotExist
}

// The individual parts of help output which can have styles applied individually
#[derive(Clone, Eq, Hash, PartialEq)]
pub enum Element {
    Headers,
    Options,
    ArgNames,
    Executable,
    Default,
    Positional,
    Divider,
    PositionalArgDescription,
    SummaryText,
    SummaryHeader
}