#--- {"source": "a != nil\na.b != nil\n!a.nil?\nself.!=(nil)\n(a || b) != nil\na + b != nil\n-a != nil\na&.!=(nil)\na != b\n"}
#--- {"source": "def a?\n  b != nil\nend\ndef self.a?\n  c\n  b != nil\nend\ndef a\n  b != nil\nend\ndef b?\n  a != nil\n  c\nend\n"}
#--- {"source": "foo(<<~X) !=\n  a\nX\n  nil\n"}
#--- {"source": "a != nil\n!a.nil?\nnot a.nil?\n!nil?\nunless a.nil?\n  b\nend\nc unless nil?\nunless a.nil? then b.nil? else c.nil? end\nif a.nil? then b end\nunless a&.nil? then b end\n", "config": {"IncludeSemanticChanges": true}}
#--- {"source": "def a?\n  !b.nil?\nend\n", "config": {"IncludeSemanticChanges": true}}
#--- {"source": "!foo(\"a\")\n  .nil?\n", "config": {"IncludeSemanticChanges": true}}
#--- {"source": "a != nil\n!a.nil?\n", "others": {"Style/NilComparison": {"Enabled": true, "EnforcedStyle": "comparison"}}}
#--- {"source": "a != nil\n!a.nil?\n", "config": {"IncludeSemanticChanges": true}, "others": {"Style/NilComparison": {"Enabled": true, "EnforcedStyle": "comparison"}}}
#--- {"source": "a != nil\n", "others": {"Style/NilComparison": {"Enabled": false, "EnforcedStyle": "comparison"}}}
