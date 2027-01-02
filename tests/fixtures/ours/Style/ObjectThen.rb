#--- {"source": "a.yield_self { |b| b }"}
#--- {"source": "a.yield_self { _1 }"}
#--- {"source": "a.yield_self { it }"}
#--- {"source": "a&.yield_self { }"}
#--- {"source": "yield_self { }"}
#--- {"source": "self.yield_self { }"}
#--- {"source": "a.yield_self(&:b)"}
#--- {"source": "yield_self(&b)"}
#--- {"source": "a.yield_self(1, &b)"}
#--- {"source": "a.yield_self(1)"}
#--- {"source": "a.yield_self"}
#--- {"source": "a.then { }"}
#--- {"source": "a.then(&:b)"}
#--- {"source": "a.yield_self(1) { }"}
#--- {"source": "a.yield_self { }.yield_self { }"}
#--- {"source": "a.then { }.yield_self { }"}
#--- {"source": "a.yield_self { yield_self { } }"}
#--- {"source": "a\n  .yield_self do |b|\n  b\nend"}
#--- {"source": "a.then { }", "config": {"EnforcedStyle": "yield_self"}}
#--- {"source": "self.then { }", "config": {"EnforcedStyle": "yield_self"}}
#--- {"source": "a.yield_self { }", "config": {"EnforcedStyle": "yield_self"}}
#--- {"source": "a.then(&b)", "config": {"EnforcedStyle": "yield_self"}}
#--- {"source": "a.then { }.yield_self { }", "config": {"EnforcedStyle": "yield_self"}}
