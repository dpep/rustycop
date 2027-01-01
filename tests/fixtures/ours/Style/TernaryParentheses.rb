#--- {"source": "(a; b) ? c : d\n(foo b) ? c : d\n(a.foo b)? c : d\n(defined? a) ? c : d\n(a&.foo b) ? c : d\n(a[1]) ? c : d\n(foo b do e end) ? c : d\n((a)) ? c : d\n() ? c : d\n"}
#--- {"source": "(a = b) ? c : d\n(a.b = c) ? c : d\n(a[1] = c) ? c : d\n(a, b = c) ? c : d\n(a += 1) ? c : d\n(A = 1) ? c : d\n"}
#--- {"source": "(a if b) ? c : d\n(a ? b : c) ? c : d\n(a unless b) ? c : d\n(a while b) ? c : d\n"}
#--- {"source": "(a and b) ? c : d\n(not a) ? c : d\n(a && b) ? c : d\n(!a) ? c : d\n(a || (b and c)) ? c : d\n"}
#--- {"source": "(a\n) ? c : d\n(a \\\n  && b) ? c : d\n(super a) ? c : d\n(é b) ? c : d\ndef f\n  (yield) ? c : d\n  (yield a) ? c : d\nend\n"}
#--- {"source": "(a in b) ? c : d\n(a in b).c(1) ? c : d\n"}
#--- {"source": "def a(b)\n  (b /1) ? c : d\n  (b -1) ? c : d\n  (__LINE__ == 1) ? c : d\n  (<<~A) ? c : d\n    a\n  A\nend\n"}
#--- {"source": "(a; b) ? c : d\na ? b : c\n(a) ? b : c\n(a = b) ? b : c\na = b ? c : d\n!a ? b : c\n(!a) ? b : c\n[a] ? b : c\na[1] ? b : c\na.b ? c : d\na b ? c : d\na == b ? c : d\n-a ? b : c\n(a; b == 1) ? c : d\n", "config": {"EnforcedStyle": "require_parentheses_when_complex"}}
#--- {"source": "a ? b : c\n(a = b) ? b : c\na.b(1) ? b : c\n(a if b) ? c : d\na ? (b ? c : d) : e\n", "config": {"EnforcedStyle": "require_parentheses", "AllowSafeAssignment": false}}
