#--- {"why":"Wide characters, and what an else may belong to."}
日本 = if a
  b
else
  c
end
日本 = if a
  b
     else
  c
end
"日本"; if a
  else
end
if a
  b
  elsif c
  d
    else
  e
end
if a
  b
else if c
  d
  else
    e
  end
end
if a then b
  else c end
unless a
  b
  else
  c
end
case a
when b
  c
  else
  d
end
case a
in b
  c
  else
  d
end
case a when b then c
else d end
	if a
		b
		else
		c
	end
#--- {"why":"Of a rescue."}
def 日本
  a
rescue
  b
  else
  c
end
private def a
  b
rescue
  c
        else
  d
end
begin
  a
rescue
  b
  else
  c
ensure
  d
end
é = begin
  a
rescue
  b
else
  c
end
foo&.bar do |a|
  b
rescue
  c
  else
  d
end
foo
  .bar do
  b
rescue
  c
else
  d
end
a = foo.bar do
  b
rescue
  c
  else
  d
end
-> do
  b
rescue
  c
  else
  d
end
foo do
  _1
rescue
  c
  else
  d
end
class A
  a
rescue
  b
  else
  c
end
class << self
  a
rescue
  b
  else
  c
end
module A
  a
rescue
  b
  else
  c
end
def self.a
  a
rescue
  b
  else
  c
ensure
  d
end
#--- {"others":{"Layout/EndAlignment":{"Enabled":true,"EnforcedStyleAlignWith":"variable"}}}
日本 = if a
  b
     else
  c
end
a << if b
  c
else
  d
end
a = b + if c
  d
else
  e
end
a = (b
  if c
  d
  else
  e
  end)
a =
  if b
    c
else
  d
  end
#--- {"others":{"Layout/EndAlignment":{"Enabled":true,"EnforcedStyleAlignWith":"start_of_line"}}}
日本 = if a
  b
else
  c
end
#--- {"why":"An elsif on the line of the if, and names before tabs and dots.","others":{"Layout/EndAlignment":{"Enabled":true,"EnforcedStyleAlignWith":"variable"}}}
if a then b elsif c
  d
  else
  e
end
a = if b then c elsif d
  e
  else
  f
end
日本	= if a
  b
  else
  c
end
foo.private def a
  b
rescue
  c
        else
  d
end
#--- {"source":"\ufeff->do\nrescue\nelse\nend\n","why":"the line starts left of its first column"}
#--- {"source":"\ufeffa.map do\nrescue\n  else\nend\n"}
