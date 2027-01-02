//! Adapted from RuboCop's `lint/shadowed_exception.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};
use std::cmp::Ordering;
use std::collections::BTreeSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ShadowedException", |config| {
        Ok(ShadowedException {
            loaded: config.loaded_constants(&EXTENSIONS),
        })
    })
}

struct ShadowedException {
    /// Names that RuboCop may have from the project's code, if that is all there is to know.
    loaded: Option<BTreeSet<String>>,
}

/// Ruby's own exceptions since 2.5, and what each derives from.
const CLASSES: [(&str, &str); 41] = [
    ("ArgumentError", "StandardError"),
    ("ClosedQueueError", "StopIteration"),
    ("EOFError", "IOError"),
    ("EncodingError", "StandardError"),
    ("Encoding::CompatibilityError", "EncodingError"),
    ("Encoding::ConverterNotFoundError", "EncodingError"),
    ("Encoding::InvalidByteSequenceError", "EncodingError"),
    ("Encoding::UndefinedConversionError", "EncodingError"),
    ("Exception", ""),
    ("FiberError", "StandardError"),
    ("FloatDomainError", "RangeError"),
    ("FrozenError", "RuntimeError"),
    ("IO::WaitReadable", ""),
    ("IO::WaitWritable", ""),
    ("IOError", "StandardError"),
    ("IndexError", "StandardError"),
    ("Interrupt", "SignalException"),
    ("KeyError", "IndexError"),
    ("LoadError", "ScriptError"),
    ("LocalJumpError", "StandardError"),
    ("Math::DomainError", "StandardError"),
    ("NameError", "StandardError"),
    ("NoMemoryError", "Exception"),
    ("NoMethodError", "NameError"),
    ("NotImplementedError", "ScriptError"),
    ("RangeError", "StandardError"),
    ("RegexpError", "StandardError"),
    ("RuntimeError", "StandardError"),
    ("ScriptError", "Exception"),
    ("SecurityError", "Exception"),
    ("SignalException", "Exception"),
    ("StandardError", "Exception"),
    ("StopIteration", "IndexError"),
    ("SyntaxError", "ScriptError"),
    ("SystemCallError", "StandardError"),
    ("SystemExit", "Exception"),
    ("SystemStackError", "Exception"),
    ("ThreadError", "StandardError"),
    ("TypeError", "StandardError"),
    ("UncaughtThrowError", "ArgumentError"),
    ("ZeroDivisionError", "StandardError"),
];

/// Those of Ruby's library, and of a newer Ruby. RuboCop has them or not.
const LIBRARY: [(&str, &str); 56] = [
    ("CSV::MalformedCSVError", "RuntimeError"),
    ("Date::Error", "ArgumentError"),
    ("IO::TimeoutError", "IOError"),
    ("IPAddr::AddressFamilyError", "IPAddr::Error"),
    ("IPAddr::Error", "ArgumentError"),
    ("IPAddr::InvalidAddressError", "IPAddr::Error"),
    ("JSON::GeneratorError", "JSON::JSONError"),
    ("JSON::JSONError", "StandardError"),
    ("JSON::NestingError", "JSON::ParserError"),
    ("JSON::ParserError", "JSON::JSONError"),
    ("Net::HTTPBadResponse", "StandardError"),
    ("Net::HTTPError", "Net::ProtocolError"),
    ("Net::HTTPFatalError", "Net::ProtoFatalError"),
    ("Net::HTTPHeaderSyntaxError", "StandardError"),
    ("Net::OpenTimeout", "Timeout::Error"),
    ("Net::POPAuthenticationError", "Net::ProtoAuthError"),
    ("Net::ProtoAuthError", "Net::ProtocolError"),
    ("Net::ProtoFatalError", "Net::ProtocolError"),
    ("Net::ProtoServerError", "Net::ProtocolError"),
    ("Net::ProtocolError", "StandardError"),
    ("Net::ReadTimeout", "Timeout::Error"),
    ("Net::SMTPAuthenticationError", "Net::ProtoAuthError"),
    ("Net::SMTPFatalError", "Net::ProtoFatalError"),
    ("Net::SMTPServerBusy", "Net::ProtoServerError"),
    ("Net::WriteTimeout", "Timeout::Error"),
    ("NoMatchingPatternError", "StandardError"),
    ("NoMatchingPatternKeyError", "NoMatchingPatternError"),
    ("OpenSSL::Cipher::CipherError", "OpenSSL::OpenSSLError"),
    ("OpenSSL::OpenSSLError", "StandardError"),
    ("OpenSSL::PKey::EC::Point::Error", "OpenSSL::OpenSSLError"),
    ("OpenSSL::PKey::PKeyError", "OpenSSL::OpenSSLError"),
    ("OpenSSL::SSL::SSLError", "OpenSSL::OpenSSLError"),
    ("OpenSSL::X509::CertificateError", "OpenSSL::OpenSSLError"),
    ("OpenURI::HTTPError", "StandardError"),
    ("OptionParser::InvalidArgument", "OptionParser::ParseError"),
    ("OptionParser::InvalidOption", "OptionParser::ParseError"),
    ("OptionParser::MissingArgument", "OptionParser::ParseError"),
    ("OptionParser::ParseError", "RuntimeError"),
    ("Psych::BadAlias", "Psych::Exception"),
    ("Psych::DisallowedClass", "Psych::Exception"),
    ("Psych::Exception", "RuntimeError"),
    ("Psych::SyntaxError", "Psych::Exception"),
    ("Regexp::TimeoutError", "RegexpError"),
    ("Resolv::ResolvError", "StandardError"),
    ("Resolv::ResolvTimeout", "Timeout::Error"),
    ("Socket::ResolutionError", "SocketError"),
    ("SocketError", "StandardError"),
    ("Timeout::Error", "RuntimeError"),
    ("URI::BadURIError", "URI::Error"),
    ("URI::Error", "StandardError"),
    ("URI::InvalidComponentError", "URI::Error"),
    ("URI::InvalidURIError", "URI::Error"),
    ("Zlib::BufError", "Zlib::Error"),
    ("Zlib::DataError", "Zlib::Error"),
    ("Zlib::Error", "StandardError"),
    ("Zlib::GzipFile::Error", "Zlib::Error"),
];

/// Those of `Errno` that every platform has. None shadows another.
const ERRNOS: [&str; 30] = [
    "EACCES",
    "EADDRINUSE",
    "EADDRNOTAVAIL",
    "EAGAIN",
    "EBADF",
    "EBUSY",
    "ECHILD",
    "ECONNABORTED",
    "ECONNREFUSED",
    "ECONNRESET",
    "EEXIST",
    "EHOSTUNREACH",
    "EINTR",
    "EINVAL",
    "EIO",
    "EISDIR",
    "ENAMETOOLONG",
    "ENETUNREACH",
    "ENOENT",
    "ENOEXEC",
    "ENOSPC",
    "ENOTCONN",
    "ENOTDIR",
    "ENOTEMPTY",
    "EPERM",
    "EPIPE",
    "EROFS",
    "ESRCH",
    "ETIMEDOUT",
    "EXDEV",
];

/// Extensions of RuboCop that load nothing but what `LOADABLE` names.
const EXTENSIONS: [&str; 11] = [
    "rubocop-capybara",
    "rubocop-discourse",
    "rubocop-factory_bot",
    "rubocop-i18n",
    "rubocop-minitest",
    "rubocop-packaging",
    "rubocop-performance",
    "rubocop-rails",
    "rubocop-rake",
    "rubocop-rspec",
    "rubocop-rspec_rails",
];

/// Names of Ruby, its library, RuboCop, `EXTENSIONS` and the gems that these load. No other
/// top-level constant is there when RuboCop looks for one.
const LOADABLE: &str = "\
    AST Abbrev ActiveSupport Addrinfo ArgumentError Array Base64 BasicObject BasicSocket \
    Benchmark BigDecimal BigMath Bignum Binding Bundler CGI CMath CSV Class ClosedQueueError \
    Comparable Complex Concurrent ConditionVariable ConnectionPool Continuation Coverage DBM DRb \
    DRbIdConv DRbObject DRbUndumped Data Date DateAndTime DateTime Delegator DidYouMean Digest \
    Dir E2MM EOFError ERB Encoding EncodingError Enumerable Enumerator Errno ErrorHighlight Etc \
    Exception Exception2MessageMapper ExceptionForMatrix FalseClass Fcntl Fiber FiberError \
    Fiddle File FileList FileTest FileUtils Find Fixnum Float FloatDomainError Forwardable \
    FrozenError GC GDBM Gem GetoptLong Hash I18n IO IOError IPAddr IPSocket IRB IndexError \
    Integer Interrupt JRuby JSON Java Kernel KeyError Kramdown LanguageServer LintRoller \
    LoadError LocalJumpError Logger Marshal MatchData Math Matrix Method Minitest Module Monitor \
    MonitorMixin Mutex Mutex_m NKF NameError NativeException Net NilClass NoMatchingPatternError \
    NoMatchingPatternKeyError NoMemoryError NoMethodError NotImplementedError Numeric Object \
    ObjectSpace Observable Open3 OpenSSL OpenStruct OpenURI OptParse OptionParser PP PStore PTY \
    Parallel ParseError Parser Pathname PowerAssert PrettyPrint Prime Prism Proc Process \
    Profiler__ Psych Queue RBS RDoc REXML RSS Racc Rack Ractor RactorLocalSingleton Rainbow Rake \
    RakeFileUtils Random Range RangeError Rational RbConfig Readline Refinement Regexp \
    RegexpError RegexpPropertyValues Reline Resolv Rinda Ripper RuboCop Ruby RubyLex RubyVM \
    RuntimeError SDBM ScanError Scanf ScriptError SecureRandom SecurityError Set Shell \
    Shellwords Signal SignalException SimpleDelegator SingleForwardable Singleton SizedQueue \
    Socket SocketError SortedSet StandardError StopIteration String StringIO StringScanner \
    Struct Symbol Sync SyntaxError SyntaxSuggest Syslog SystemCallError SystemExit \
    SystemStackError TCPServer TCPSocket TSort TZInfo Tempfile Test Thread ThreadError \
    ThreadGroup ThreadsWait Time Timeout TracePoint Tracer TrueClass Truffle TruffleRuby \
    TypeError TypeProf UDPSocket UNIXServer UNIXSocket URI UnboundMethod UncaughtThrowError \
    Unicode UnicodeNormalize Vector WEBrick WIN32OLE Warning WeakRef Win32 Win32API XMLRPC YAML \
    ZeroDivisionError Zlib";

#[derive(Clone, Copy, PartialEq)]
enum Exception<'a> {
    /// No constant.
    Nil,
    Known(&'a str),
    /// One of `LIBRARY`.
    Optional(&'a str),
    /// RuboCop has it only if something loaded it.
    Unknown,
}
use Exception::{Known, Nil, Optional, Unknown};

/// The answer depends on what RuboCop has loaded.
struct Unsure;

impl Cop for ShadowedException {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Rescue])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut rescues = node.resbody_branches();
        if rescues
            .next()
            .is_none_or(|first| is_rescue_modifier(cx, first))
        {
            return;
        }
        let groups = node
            .resbody_branches()
            .map(|rescue| self.exceptions(rescue));
        let groups: Vec<Vec<_>> = groups.collect();
        match whatever_is_loaded(&groups) {
            Ok(None) => {}
            Ok(Some(index)) => {
                if let Some(rescue) = node.resbody_branches().nth(index) {
                    cx.offense(rescue, "Do not shadow rescued Exceptions.");
                }
            }
            Err(Unsure) => cx.hand_over("an exception that isn't Ruby's own"),
        }
    }
}

/// The answer, if it is the same with and without each of `LIBRARY`.
fn whatever_is_loaded<'a>(groups: &[Vec<Exception<'a>>]) -> Result<Option<usize>, Unsure> {
    let mut names = Vec::new();
    for one in groups.iter().flatten() {
        if let Optional(name) = one
            && !names.contains(name)
        {
            names.push(name);
        }
    }
    if names.len() > 6 {
        return Err(Unsure);
    }
    let resolve = |one: Exception<'a>, loaded: u32| match one {
        Optional(name) => match names.iter().position(|known| *known == name) {
            Some(at) if loaded & 1 << at != 0 => Known(name),
            _ => Nil,
        },
        other => other,
    };
    let answer = |loaded| {
        let resolved = groups
            .iter()
            .map(|group| group.iter().map(|one| resolve(*one, loaded)).collect());
        shadowing(&resolved.collect::<Vec<Vec<_>>>())
    };
    let first = answer(0)?;
    let is_same = |loaded| answer(loaded).is_ok_and(|other| other == first);
    match (1..1 << names.len()).all(is_same) {
        true => Ok(first),
        false => Err(Unsure),
    }
}

/// The first `rescue` that shadows one.
fn shadowing(groups: &[Vec<Exception<'_>>]) -> Result<Option<usize>, Unsure> {
    let mut found = None;
    for (index, group) in groups.iter().enumerate() {
        if has_several_levels(group)? {
            found = found.or(Some(index));
        }
    }
    for (index, pair) in groups.windows(2).enumerate() {
        if !is_sorted(&pair[0], &pair[1])? {
            found = found.or(Some(index));
        }
    }
    Ok(found)
}

/// `contains_multiple_levels_of_exceptions?`
fn has_several_levels(group: &[Exception<'_>]) -> Result<bool, Unsure> {
    if group.len() > 1 && group.contains(&Known("Exception")) {
        return Ok(true);
    }
    for (index, one) in group.iter().enumerate() {
        for other in &group[index + 1..] {
            let is_errno =
                |one: &Exception<'_>| matches!(one, Known(name) if name.starts_with("Errno::"));
            if !(is_errno(one) && is_errno(other)) && compare(*one, *other)?.is_some() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether the second comes after the first, or has nothing to do with it.
fn is_sorted(first: &[Exception<'_>], second: &[Exception<'_>]) -> Result<bool, Unsure> {
    let all = Known("Exception");
    let is_none = |group: &[Exception<'_>]| group.iter().all(|one| *one == Nil);
    if first.contains(&all) {
        return Ok(false);
    }
    if second.contains(&all) || is_none(first) || is_none(second) {
        return Ok(true);
    }
    for (one, other) in first.iter().zip(second) {
        // Whatever it is, it isn't above Ruby's `StandardError`.
        if let (Unknown, Known("StandardError")) = (one, other) {
            return Ok(true);
        }
        match (one, other) {
            (Nil, Nil) => {}
            _ => match compare(*one, *other)? {
                Some(Ordering::Equal) => {}
                order => return Ok(order != Some(Ordering::Greater)),
            },
        }
    }
    Ok(first.len() <= second.len())
}

/// Ruby's `<=>` of two classes.
fn compare(one: Exception<'_>, other: Exception<'_>) -> Result<Option<Ordering>, Unsure> {
    match (one, other) {
        (Nil, _) | (_, Nil) => Ok(None),
        (Known(one), Known(other)) => Ok(if one == other {
            Some(Ordering::Equal)
        } else if derives(one, other) {
            Some(Ordering::Less)
        } else if derives(other, one) {
            Some(Ordering::Greater)
        } else {
            None
        }),
        _ => Err(Unsure),
    }
}

fn derives(mut name: &str, from: &str) -> bool {
    while let Some(parent) = parent(name) {
        if parent == from {
            return true;
        }
        name = parent;
    }
    false
}

fn parent(name: &str) -> Option<&'static str> {
    if name.starts_with("Errno::") {
        return Some("SystemCallError");
    }
    let class = CLASSES
        .iter()
        .chain(&LIBRARY)
        .find(|(known, _)| *known == name);
    class.map(|(_, parent)| *parent)
}

impl ShadowedException {
    fn exceptions<'a>(&self, rescue: Node<'a>) -> Vec<Exception<'a>> {
        let named: Vec<_> = rescue
            .exceptions()
            .map(|node| self.exception(node))
            .collect();
        match named.is_empty() {
            true => vec![Known("StandardError")],
            false => named,
        }
    }

    /// `Kernel.const_get` in RuboCop's process, which hasn't loaded the project.
    fn exception<'a>(&self, node: Node<'a>) -> Exception<'a> {
        let name = node.source();
        let name = name.strip_prefix("::").unwrap_or(name);
        let is_const = |part: &str| part.starts_with(char::is_uppercase);
        if node.kind() != Kind::Const || !name.split("::").all(is_const) {
            return Nil;
        }
        let has = |classes: &[(&str, &str)]| classes.iter().any(|(known, _)| *known == name);
        let errno = name.strip_prefix("Errno::");
        if has(&CLASSES) || errno.is_some_and(|name| ERRNOS.contains(&name)) {
            return Known(name);
        }
        if has(&LIBRARY) {
            return Optional(name);
        }
        let top = name.split("::").next().unwrap_or(name);
        let is_loadable = LOADABLE.split(' ').any(|known| known == top);
        match &self.loaded {
            Some(loaded) if !is_loadable && !loaded.contains(top) => Nil,
            _ => Unknown,
        }
    }
}
