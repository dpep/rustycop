#---
def é a, b
end
def self.a(b); end
def c \
  d
end
def e; end
def f(); end
#--- {"config":{"EnforcedStyle":"require_no_parentheses"}}
def é(a) b end
def c(d); e end
def f(g) # h
end
def i(*) = 1
def j(*); end
def k(**); end
def l(&); end
def m((a, b)); end
def n(
  a)
end
def o(a,
  b)
end
def p(); end
def q a; end
def r(...); end
def s(*t, **u, &v); end
#--- {"config":{"EnforcedStyle":"require_no_parentheses_except_multiline"}}
def é(a); end
def c(a,
  b)
end
def d a,
  b
end
def e; end
