#--- {"source": "a == nil\na === nil\na != nil\nnil == a\na.nil?\na == nil && b\n!a == nil\na b == nil\n-a == nil\na ? b : c == nil\na..b == nil\nself == nil\na&.==(nil)\n"}
#--- {"source": "a.nil?\nnil?\na&.nil?\na.b.nil?\n!a.nil?\n(a || b).nil?\na == nil\n", "config": {"EnforcedStyle": "comparison"}}
#--- {"source": "a.nil? # b\na\n  .nil? # b\na # b\n  .nil?\na.nil?\na.b { # c\n}.nil?\n", "config": {"EnforcedStyle": "comparison"}}
