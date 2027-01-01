//! Unit vocabulary shared by argument parsing and contextual completion.

macro_rules! unit_catalog {
    (units: [$(($name:literal, $symbol:literal)),* $(,)?],
     prefixes: [$(($prefix:literal, $short:literal)),* $(,)?],) => {
        /// SI units and their printed symbols.
        pub const UNITS: &[(&str, &str)] = &[$(($name, $symbol)),*];
        /// Case-sensitive unit prefixes and their printed symbols.
        pub const UNIT_PREFIXES: &[(&str, &str)] = &[$(($prefix, $short)),*];
        /// Recipes restricted to a measurement's unit argument.
        pub const UNIT_COMMANDS: &[(&str, &str, &str)] = &[
            $(($name, $symbol, concat!("\\", $name)),)*
            $(($prefix, $short, concat!("\\", $prefix)),)*
            ("per", "Per", r"\per"),
            ("squared", "Squared", r"\squared"),
            ("cubed", "Cubed", r"\cubed"),
        ];
    };
}

unit_catalog! {
    units: [
        ("metre", "m"),
        ("meter", "m"),
        ("gram", "g"),
        ("kilogram", "kg"),
        ("second", "s"),
        ("ampere", "A"),
        ("kelvin", "K"),
        ("mole", "mol"),
        ("candela", "cd"),
        ("hertz", "Hz"),
        ("newton", "N"),
        ("pascal", "Pa"),
        ("joule", "J"),
        ("watt", "W"),
        ("coulomb", "C"),
        ("volt", "V"),
        ("ohm", "Ω"),
        ("farad", "F"),
        ("tesla", "T"),
        ("henry", "H"),
        ("weber", "Wb"),
        ("electronvolt", "eV"),
        ("litre", "L"),
        ("liter", "L"),
        ("minute", "min"),
        ("hour", "h"),
        ("degreeCelsius", "°C"),
        ("radian", "rad"),
        ("lux", "lx"),
        ("lumen", "lm"),
        ("becquerel", "Bq"),
        ("gray", "Gy"),
        ("sievert", "Sv"),
        ("tonne", "t"),
        ("day", "d"),
        ("percent", "%"),
        ("bar", "bar"),
    ],

    prefixes: [
        ("femto", "f"),
        ("pico", "p"),
        ("nano", "n"),
        ("micro", "μ"),
        ("milli", "m"),
        ("centi", "c"),
        ("deci", "d"),
        ("hecto", "h"),
        ("kilo", "k"),
        ("mega", "M"),
        ("giga", "G"),
        ("tera", "T"),
    ],
}
