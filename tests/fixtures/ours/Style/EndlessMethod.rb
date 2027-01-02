#--- {"source": "def a = (b = -> {\n  c\n})"}
#--- {"source": "def a =\n  b"}
#--- {"source": "def self.a(b) =\n  c"}
#--- {"source": "def a =\n  def b =\n    c"}
#--- {"source": "def a = <<~A\n  b\nA"}
#--- {"source": "def a() =\n  b"}
#--- {"source": "private def a =\n  b"}
#--- {"source": "def a = b", "config": {"EnforcedStyle": "disallow"}}
#--- {"source": "def a = (def b = c)", "config": {"EnforcedStyle": "disallow"}}
#--- {"source": "def self . a = b", "config": {"EnforcedStyle": "disallow"}}
#--- {"source": "def a.b(c) = d", "config": {"EnforcedStyle": "disallow"}}
#--- {"source": "def a = def b = <<~A\nA", "config": {"EnforcedStyle": "disallow"}}
#--- {"source": "def a = b if c", "config": {"EnforcedStyle": "disallow"}}
#--- {"source": "def a; b end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a b; c end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a b, c = 1\n  d\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a()\n b end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def self.a b\n  c\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  b # c\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a # b\n  c\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  # b\n  c\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  b c\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  b(c,\n    d)\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  <<~A\n  A\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a; b end if c", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a; b end && c", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "c && def a; b end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "c if def a; b end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "(def a; b end) while c", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "c ? def a; b end : d", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "if c then def a; b end end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a =\n  def b; c end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  def b; c end\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  b = 1, 2\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  b do end\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  not b\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "x = def a; b end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a=(b); c end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  (b; c)\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a ((b, c)); d end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  b rescue c\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a; end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a \\\n  b\n  c\nend", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def é a; b; end", "config": {"EnforcedStyle": "require_single_line"}}
#--- {"source": "def a\n  b(c,\n    d)\nend", "config": {"EnforcedStyle": "require_always"}, "others": {"Layout/LineLength": {"Enabled": true, "Max": 18}, "Layout/SpaceInsideParens": {"Enabled": true, "EnforcedStyle": "space"}}}
#--- {"source": "def a b; c end", "config": {"EnforcedStyle": "require_always"}, "others": {"Layout/LineLength": {"Enabled": true, "Max": 18}, "Layout/SpaceInsideParens": {"Enabled": true, "EnforcedStyle": "space"}}}
#--- {"source": "\tdef a; bcd(efg, hij) end", "config": {"EnforcedStyle": "require_always"}, "others": {"Layout/LineLength": {"Enabled": true, "Max": 18}, "Layout/SpaceInsideParens": {"Enabled": true, "EnforcedStyle": "space"}}}
#--- {"source": "def a; bcdefghijk end", "config": {"EnforcedStyle": "require_always"}, "others": {"Layout/LineLength": {"Enabled": true, "Max": 18}, "Layout/SpaceInsideParens": {"Enabled": true, "EnforcedStyle": "space"}}}
#--- {"source": "def a =\n  def b; c end", "config": {"EnforcedStyle": "require_always"}, "others": {"Layout/LineLength": {"Enabled": true, "Max": 18}, "Layout/SpaceInsideParens": {"Enabled": true, "EnforcedStyle": "space"}}}
#--- {"source": "def a\n  def b; c end\nend", "config": {"EnforcedStyle": "require_always"}, "others": {"Layout/LineLength": {"Enabled": true, "Max": 18}, "Layout/SpaceInsideParens": {"Enabled": true, "EnforcedStyle": "space"}}}
#--- {"source": "def a\n  def b\n    c\n  end\nend", "config": {"EnforcedStyle": "require_always"}, "others": {"Layout/LineLength": {"Enabled": true, "Max": 18}, "Layout/SpaceInsideParens": {"Enabled": true, "EnforcedStyle": "space"}}}
#--- {"source": "def a b; c end # 123", "config": {"EnforcedStyle": "require_always"}, "others": {"Layout/LineLength": {"Enabled": true, "Max": 18}, "Layout/SpaceInsideParens": {"Enabled": true, "EnforcedStyle": "space"}}}
#--- {"source": "def é; éééééééééééé end", "config": {"EnforcedStyle": "require_always"}, "others": {"Layout/LineLength": {"Enabled": true, "Max": 18}, "Layout/SpaceInsideParens": {"Enabled": true, "EnforcedStyle": "space"}}}
#--- {"source": "def a =\n  b", "config": {"EnforcedStyle": "allow_always"}}
#--- {"source": "<<-A # a comment\n#{def b\nc # another\nend}\nA\n", "config": {"EnforcedStyle": "require_always"}}
