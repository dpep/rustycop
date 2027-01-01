#--- {"source": "for a in 1..2 do\n  b\nend\nfor a in (1..2); b; end\nfor a in b && c do d end\nfor a in b + c\nend\nfor a in b&.c do\nend\nfor a in b[1] do\nend\nfor a in -b do\nend\n"}
#--- {"source": "for a, in b do\nend\nfor a, b in c do\nend\nfor (a, ), b in c do\nend\nfor (a, (b,)), *é in c do\nend\nfor *a in c do\nend\nfor (a, b) in c do\nend\n"}
#--- {"source": "for @a in b do\nend\nfor a.b in c do\nend\nfor a[0] in c do\nend\nfor a in c do\n  it\nend\nfor a in c do\n  d { it }\nend\nfor a in c do\n  it(1)\nend\nfor a in c do\n  x = it\nend\n"}
#--- {"source": "a { for b in c do\n  _1\nend }\na { for b in c do\n  it\nend }\n"}
#--- {"source": "a.each do |b|\n  c\nend\na.each {\n}\na&.each { |b, (c, d), (e)|\n  f }\na.each do |b,|\n c\nend\na.each do |*b|\n c\nend\na.each do |b, *c|\n c\nend\na.each do |b;c|\nend\na.each do |(*b)|\n c\nend\na.each do |b = 1|\nend\n", "config": {"EnforcedStyle": "for"}}
#--- {"source": "a.each do\n  _1\nend\na.each do\n  it\nend\neach do |a|\nend\na.each(1) do |b|\nend\na.each { |b| c }\na.each do |b| c end\n", "config": {"EnforcedStyle": "for"}}
#--- {"source": "a\n  .b\n  .each do |é|\n  c\nend\na.each do |b| # c\n  d\nrescue\n  e\nend\na.each do |b|\n  d\nensure\n  e\nend\na.b do 1 end.each do |c|\n d\nend\na.b { 1 }.each do |c|\n d\nend\n", "config": {"EnforcedStyle": "for"}}
#--- {"source": "a.each do |b|\n  c = 1\nend\nc\nb()\n", "config": {"EnforcedStyle": "for"}}
#--- {"source": "a.each do |b|\n  c { d = 1 }\nend\nd\n", "config": {"EnforcedStyle": "for"}}
#--- {"source": "def x\n  a.each do |b|\n    c = 1\n  end\n  def y; b; end\n  z { b }\nend\n", "config": {"EnforcedStyle": "for"}}
#--- {"source": "x { a.each do |b|\n  c = 1\nend }\nb\n", "config": {"EnforcedStyle": "for"}}
#--- {"source": "b\na.each do |b|\n  b\nend\n", "config": {"EnforcedStyle": "for"}}
#--- {"source": "a.each { |b|c\n d}\n", "config": {"EnforcedStyle": "for"}}
