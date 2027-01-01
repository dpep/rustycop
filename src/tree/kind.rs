//! The parser gem's node types, and what each one's children mean.

/// One entry of a node's positional children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A node that is always there.
    One,
    /// A node, or `nil` when its presence bit is off. Bits count the `Opt`s
    /// of a kind from the left.
    Opt,
    /// Any number of nodes. At most an `Opt` or a `One` follows.
    Rest,
    Name,
    /// A name, or `nil`.
    NameOrNil,
    /// A name, or no child at all.
    NameIfAny,
    Value,
    /// A number kept in the record: a group or parameter count.
    Count,
    /// A regexp's flags, one name for each.
    Letters,
}

macro_rules! kinds {
    ($($(#[$doc:meta])* $kind:ident $name:literal [$($shape:ident)*])*) => {
        /// Parser-gem node types. `repr(u8)` so dispatch is an array index.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        #[non_exhaustive]
        pub enum Kind { $($(#[$doc])* $kind,)* }

        impl Kind {
            pub const ALL: &'static [Kind] = &[$(Kind::$kind,)*];

            /// The parser gem's name for it, such as `op_asgn`.
            pub fn name(self) -> &'static str {
                match self { $(Kind::$kind => $name,)* }
            }

            /// `None` for a type RuboCop's trees never contain.
            pub fn from_name(name: &str) -> Option<Kind> {
                match name { $($name => Some(Kind::$kind),)* _ => None }
            }

            #[inline]
            pub(crate) const fn shape(self) -> &'static [Shape] {
                match self { $(Kind::$kind => &[$(Shape::$shape,)*],)* }
            }
        }
    };
}

kinds! {
    Send "send" [Opt Name Rest]
    /// `a&.b`
    Csend "csend" [Opt Name Rest]
    Super "super" [Rest]
    /// `super` that passes on the method's own arguments.
    Zsuper "zsuper" []
    Yield "yield" [Rest]
    Block "block" [One One Opt]
    Numblock "numblock" [One Count Opt]
    Itblock "itblock" [One Name Opt]
    BlockPass "block_pass" [Opt]
    Splat "splat" [Rest]
    Kwsplat "kwsplat" [Opt]
    ForwardedArgs "forwarded_args" []
    ForwardedRestarg "forwarded_restarg" []
    ForwardedKwrestarg "forwarded_kwrestarg" []

    /// Parentheses, an interpolation, or several statements in a row.
    Begin "begin" [Rest]
    Kwbegin "kwbegin" [Rest]
    Rescue "rescue" [Opt Rest Opt]
    Resbody "resbody" [Opt Opt Opt]
    Ensure "ensure" [Opt Opt]
    /// `if`, `unless`, `elsif`, a modifier or a ternary.
    If "if" [One Opt Opt]
    While "while" [One Opt]
    Until "until" [One Opt]
    WhilePost "while_post" [One Opt]
    UntilPost "until_post" [One Opt]
    For "for" [One One Opt]
    Case "case" [Opt Rest Opt]
    When "when" [Rest Opt]
    CaseMatch "case_match" [Opt Rest Opt]
    InPattern "in_pattern" [One Opt Opt]
    IfGuard "if_guard" [One]
    UnlessGuard "unless_guard" [One]
    EmptyElse "empty_else" []
    Return "return" [Rest]
    Break "break" [Rest]
    Next "next" [Rest]
    Redo "redo" [Rest]
    Retry "retry" [Rest]
    And "and" [One One]
    Or "or" [One One]
    Defined "defined?" [Rest]
    /// `BEGIN { }`
    Preexe "preexe" [Opt]
    /// `END { }`
    Postexe "postexe" [Opt]

    Def "def" [Name One Opt]
    Defs "defs" [One Name One Opt]
    Class "class" [One Opt Opt]
    Module "module" [One Opt]
    Sclass "sclass" [One Opt]
    Alias "alias" [One One]
    Undef "undef" [Rest]

    Args "args" [Rest]
    Arg "arg" [Name]
    Optarg "optarg" [Name One]
    Restarg "restarg" [NameIfAny]
    Kwarg "kwarg" [Name]
    Kwoptarg "kwoptarg" [Name One]
    Kwrestarg "kwrestarg" [NameIfAny]
    Kwnilarg "kwnilarg" []
    Blockarg "blockarg" [NameOrNil]
    Blocknilarg "blocknilarg" []
    Shadowarg "shadowarg" [Name]
    ForwardArg "forward_arg" []

    /// A value is absent when the target belongs to an `OpAsgn` or `Mlhs`.
    Lvasgn "lvasgn" [Name Rest]
    Ivasgn "ivasgn" [Name Rest]
    Gvasgn "gvasgn" [Name Rest]
    Cvasgn "cvasgn" [Name Rest]
    Casgn "casgn" [Opt Name Rest]
    OpAsgn "op_asgn" [One Name One]
    OrAsgn "or_asgn" [One One]
    AndAsgn "and_asgn" [One One]
    Masgn "masgn" [One One]
    Mlhs "mlhs" [Rest]

    Lvar "lvar" [Name]
    Ivar "ivar" [Name]
    Gvar "gvar" [Name]
    Cvar "cvar" [Name]
    Const "const" [Opt Name]
    Cbase "cbase" []
    NthRef "nth_ref" [Count]
    BackRef "back_ref" [Name]
    SelfRef "self" []
    Nil "nil" []
    True "true" []
    False "false" []

    Int "int" [Value]
    Float "float" [Value]
    Rational "rational" [Value]
    Complex "complex" [Value]
    Str "str" [Value]
    Dstr "dstr" [Rest]
    Xstr "xstr" [Rest]
    Sym "sym" [Name]
    Dsym "dsym" [Rest]
    Regexp "regexp" [Rest]
    Regopt "regopt" [Letters]
    Array "array" [Rest]
    Hash "hash" [Rest]
    Pair "pair" [One One]
    Irange "irange" [Opt Opt]
    Erange "erange" [Opt Opt]
    Iflipflop "iflipflop" [Opt Opt]
    Eflipflop "eflipflop" [Opt Opt]
    MatchCurrentLine "match_current_line" [One]
    /// `/literal/ =~ x`, whose named groups become variables.
    MatchWithLvasgn "match_with_lvasgn" [One One]

    /// `x => pattern`
    MatchPattern "match_pattern" [One One]
    /// `x in pattern`
    MatchPatternP "match_pattern_p" [One One]
    ArrayPattern "array_pattern" [Rest]
    /// `in a,`
    ArrayPatternWithTail "array_pattern_with_tail" [Rest]
    HashPattern "hash_pattern" [Rest]
    FindPattern "find_pattern" [Rest]
    ConstPattern "const_pattern" [One One]
    MatchVar "match_var" [Name]
    MatchRest "match_rest" [Rest]
    MatchNilPattern "match_nil_pattern" []
    MatchAlt "match_alt" [One One]
    MatchAs "match_as" [One One]
    Pin "pin" [One]
}

/// Whether a kind carries a name.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Naming {
    Never,
    /// As the node's flag says.
    Maybe,
    Always,
}

/// By kind. Names are asked for too often to search the shape each time.
static NAMING: [Naming; Kind::ALL.len()] = {
    let mut naming = [Naming::Never; Kind::ALL.len()];
    let mut kind = 0;
    while kind < naming.len() {
        let shape = Kind::ALL[kind].shape();
        let mut i = 0;
        while i < shape.len() {
            match shape[i] {
                Shape::Name => naming[kind] = Naming::Always,
                Shape::NameOrNil | Shape::NameIfAny => naming[kind] = Naming::Maybe,
                _ => {}
            }
            i += 1;
        }
        kind += 1;
    }
    naming
};

impl Kind {
    #[inline]
    pub(super) fn naming(self) -> Naming {
        NAMING[self as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for &kind in Kind::ALL {
            assert_eq!(Kind::from_name(kind.name()), Some(kind));
        }
        assert_eq!(Kind::from_name("ident"), None);
    }

    /// `Node::slots` decides where `Rest` ends by looking one child ahead.
    #[test]
    fn at_most_one_node_follows_a_rest() {
        for &kind in Kind::ALL {
            let after = kind.shape().iter().skip_while(|s| **s != Shape::Rest);
            assert!(after.count() <= 2, "{kind:?}");
        }
    }
}
