#---
if a
  b
end
unless a
  b
end
if a
  def b = 1
end
if a
  def b; end
end
if a
  def self.b() = 1
end
if a = 1
  b
end
if a = 1
  a
end
a = 2
if (a = 1)
  a
end
if x = y
  x.z
end
if defined?(q)
  q = 1
end
if defined?(a)
  b
end
if defined?(@c)
  b
end
if defined?(zz)
  b
end
if defined?(a.b)
  a
end
if defined?(a) && b
  a = 1
end
if defined?(w(1))
  a
end
if a
  b if c
end
if a
  b while c
end
if a
  b rescue c
end
if a
  b do
    c
  end
end
if a
  # b
  c
end
if a # b
  c
end
if a
  b # c
end
if a
  b
end # c
x = if a
  b
end
foo(if a
  b
end)
[1, if a
  b
end]
(if a
  b
end)
if a
  b
end.c
if a; b; end
if a then b end
if a and b
  c
end
unless a or b
  not c
end
if a
  <<~B
    c
  B
end
if a
  b c, d
end
if a
  b = c
end
if a
  b ? c : d
end
if a
  (b; c)
end
if a
  b; c
end
if a
end
if a
  b
elsif c
  d
end
if a
  if b
    c
  end
end
if a
  if b
    c
  else
    d
  end
end
if a
  foo
end if b
if x in {a:}
  b
end
if x in {a: 1}
  b
end
if a
  { b: 1 }
end
if a
  foo b: c, d:
end
if a
  foo d:
end
if a
  "b
  c"
end
#--- {"why":"One line may be too long, a comment that turns cops off aside.","others":{"Layout/LineLength":{"Enabled":true,"Max":80,"AllowURI":true,"AllowCopDirectives":true}}}
if aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
end
if aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
end
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb if aaaa
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb if aaaa # rubocop:disable Style/Foo
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb if aaaa # a comment that is long
if aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  bbbbbbbbbbbbbbbbbbbbbbbbbbbbb
end
if aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
end
if aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  bbbbbbbbbbbbbbbbbbbbbbbbbbbbb
end # c
xxxx = if aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  bbbbbbbbbbbbbbbbbbbbbb
end
xxxx = if aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  bbbbbbbbbbbbbbbbbbbbbbbb
end
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb if aa
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb if aa
x = bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb if aa
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb if aa; c
#---
c = 1
[1].each do |b|
  d = 1
  if defined?(b)
    b.c
  end
end
foo((), if a
  b
end)
#--- {"others":{"Layout/LineLength":{"Enabled":false,"Max":80}}}
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb if aaaa # a comment that is long
#--- {"source": "unless defined?(defined?(a))\n  a\nend\n"}
#--- {"source": "if defined?(a) && b\n  a\nend\n"}
