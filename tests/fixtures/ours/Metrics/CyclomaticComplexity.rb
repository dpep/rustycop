#--- {"config": {"Max": 0}}
def a; end
def a; b; end
def a; if b then c else d end; end
def a; b ? c : d; end
def a; b unless c; end
def a; while b do c end; end
def a; until b do c end; end
def a; begin; b; end while c; end
def a; for b in c do d end; end
def a; b rescue c; end
def a; case b when 1 then c when 2 then d else e end; end
def a; case b; in 1 then c; in 2 then d else e end; end
def a; b && c || d; end
def a; b ||= c; end
def a; b &&= c; end
def a; b += c; end
def a; b.map { c }; end
def a; b.foo { c }; end
def a; b.map(&:c); end
def a; b.foo(&:c); end
def a; b.map { _1 }; end
def a; b.map { it }; end
def a(b); b&.c; b&.d; end
def a(b); b&.c; b = 1; b&.d; end
def a(b); b&.c; e = 1; b&.d; end
def a; b&.c; b&.d; end
def a; @b&.c; @b&.d; end
def a(b, c); b&.d; c&.d; end
def self.a; b if c; end
define_method(:a) { b if c }
#---
# Exactly as much as allowed, and one more.
def a; 1 if b; 2 if b; 3 if b; 4 if b; 5 if b; 6 if b; end
def a; 1 if b; 2 if b; 3 if b; 4 if b; 5 if b; 6 if b; 7 if b; end
#--- {"config": {"Max": 0, "AllowedMethods": ["a"], "AllowedPatterns": ["^b"]}}
def a; d; end
def b; d; end
def bb; d; end
def c; d; end
define_method(:a) { d }
define_method(:b1) { d }
define_method(:c) { d }
