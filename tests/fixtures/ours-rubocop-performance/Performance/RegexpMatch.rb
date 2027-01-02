#---
def a
  if b =~ /c/ then d end
  if b !~ /c/ then d end
  if /c/ =~ b then d end
  if b.match(/c/) then d end
  if /c/.match(b) then d end
  if b.match(/c/, 1) then d end
  if b.match(c, 1) then d end
  if b.match(c) then d end
  if b.match(c, d) then d end
  if b.match('c') then d end
  if :b.match(c) then d end
  if /c/ === b then d end
  if /c/i === b then d end
  if /c/ix === b then d end
  if /c#{d}/ === b then d end
  if C === b then d end
  if b =~ c then d end
  if b =~ C then d end
  if b =~ 'c' then d end
  if b =~ "c#{d}" then d end
  if B =~ c then d end
  if /(?<e>c)/ =~ b then d end
  if b =~ /(?<e>c)/ then d end
  if b&.match(/c/) then d end
  if !(b =~ /c/) then d end
  if b =~ /c/ && d then d end
  if b.=~(/c/) then d end
  if b =~ (/c/) then d end
  if match(/c/) then d end
  if b =~ c.d(e) then d end
end
#---
def a
  if b =~ /c/
    $1
  end
end
def a
  if b =~ /c/
    d
  elsif b =~ /e/
    $~
  else
    f
  end
end
def a
  d if b =~ /c/
  $1
end
def a
  $1 if b =~ /c/
  d if b =~ /c/
end
def a
  d if b =~ /c/
  e if b =~ /c/
  $&
end
def a
  if b =~ /c/
    def d = $1
    self.class.class_eval { $1 }
  end
end
def a
  b if b =~ /c/
  Regexp.last_match
  b if b =~ /c/
  Regexp.last_match(1)
  b if b =~ /c/
  Regexp.last_match(1, 2)
  ::Regexp.last_match
  b if b =~ /c/
  A::Regexp.last_match
  b if b =~ /c/
  $MATCH
  b if b =~ /c/
  $LAST_PAREN_MATCH
  $a
  b if b =~ /c/
  $'
end
b if b =~ /c/
def a = $1
class A
  b if b =~ /c/
  $1
  class << self
    b if b =~ /c/
    def b = $1
    $2
  end
end
module B
  b if b =~ /c/
end
$1
#---
case
when a =~ /b/, c.match(/d/)
  1
when a =~ /b/
  $1
when /b/ === a then 2
else 3
end
case a
when b =~ /c/ then 1
end
a =~ /b/ ? c : d
a =~ /b/ ? $1 : d
c unless a =~ /b/
$1 unless a !~ /b/
unless a =~ /b/
  c
else
  $1
end
def self.a(b = (1 if c =~ /d/), e: $1)
  f if e =~ /g/
end
#---
if a =~ /b/
  if c =~ /d/
    $1
  end
  $2
end
x = if a =~ /b/ then 1 end
y = (1 if a =~ /b/)
z = proc { |k| $1 if k =~ /b/ }
foo(1) if a =~ /b/ and $1
