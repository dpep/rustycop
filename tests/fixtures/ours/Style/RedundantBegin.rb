#--- {"ruby":"3.4"}
def a
  begin
    é
  rescue
    1
  end
end
def b = begin
  c
end
def d = begin é end
a do
  begin
    é
  ensure
    1
  end
end
a { begin; b; rescue; 1; end }
-> do
  begin; b; rescue; 1; end
end
if a
  begin
    é
    b
  end
elsif c
  begin
    d
  rescue
    e
  end
else
  begin
    f
  end
end
case a
when 1
  begin
    b
    c
  end
else
  begin
    d
    e
  end
end
case a
in 1
  begin
    b
    c
  end
end
while a
  begin
    b
    c
  end
end
until a
  begin
    b
  rescue
    c
  end
end
begin
  a
end while b
begin
  a
  b
end
#--- {"why":"Nested."}
begin
  begin
    é
  end
end
begin
  begin
    a
  rescue
    b
  end
  c
end
begin
end
foo(begin; a; end)
begin; a; end && b
begin; a; end.b
#--- {"why":"The value of something."}
é = begin
  a
end
a = begin # é
  # b
  c
end
a ||= begin
  b if c
end
a ||= begin
  b
  c
end
a ||= begin
  b(1,
    2) { c if d }
end
a = b = begin
  c 1
end
d(a = begin
  c 1
end)
[a = begin
  c 1 do
    d
  end
end]
if (a = begin; b 1; end)
  a = begin; b 1; end
end
if a = begin; b 1; end
  1
end
while a = begin; b 1; end
end
case a
when b = begin; c 1; end
  b = begin; c 1; end
end
c ? a = begin; b 1; end : 2
a = begin
  not b
end
a = begin
  b and c
end
a = begin
  b.c = 1
end
a = begin
  defined? b
end
a = begin
  super 1
end
a.b = begin; c; end
a&.b = begin; c; end
def a(b = begin; c 1; end, d: begin; e f; end)
  return begin; g 1; end
end
a { next begin; b; end }
loop { break begin; b; end }
#--- {"why":"With a modifier."}
begin
  é
end if a
begin
  a
end if b # c
begin
  a
  # é
end unless b
begin
  a

end if b; c
begin a end if b
c if begin
  b
end
begin
  a
end rescue b
(begin
  a
end; b)
(begin
  a
  # b
end; c)
if a
  begin
    b
  end end
#---
a ? begin; b; end : begin; c; d; end
a ? begin; b if c; end : begin; end
a ? begin; b and c; end : begin; d; rescue; e; end
#--- {"others":{"Layout/LineLength":{"Enabled":true,"Max":20}}}
a = begin
  éééééééééééé(1)
end
a = begin
  ééééééééééééé(1)
end
a = begin
  éééééé if aaa
end
a = begin
  ééééééé if aaa
end
a = begin
  b(1, 2, 3, 4, 5, 6, 7,
    8) { c }
end
#--- {"others":{"Layout/LineLength":{"Enabled":true,"Max":20},"Layout/SpaceInsideParens":{"Enabled":true,"EnforcedStyle":"compact"}}}
a = begin
  éééé if aaa
end
a = begin
  ééééé if aaa
end
#--- {"others":{"Style/MultilineMemoization":{"Enabled":true}}}
a ||= begin
  b and
    c
end
a = begin
  b and
    c
end
a ||= begin
  b(1,
    2)
end
#--- {"why":"The condition."}
if begin
  a
  b
end
  c
end
case begin
  a
  b
end
when 1
  2
end
case a
when begin
  b
  c
end
  2
end
#---
d(a = begin
  defined? é
end)
#--- {"others":{"Layout/LineLength":{"Enabled":true,"Max":20},"Layout/SpaceInsideParens":{"Enabled":true,"EnforcedStyle":"compact"}},"why":"With a space inside, the parentheses take four columns."}
a = begin
  éééééé if aaa
end
#--- {"others":{"Layout/LineLength":{"Enabled":true,"Max":20},"Layout/SpaceInsideParens":{"Enabled":true,"EnforcedStyle":"space"}}}
a = begin
  éééééé if aaa
end
#--- {"others":{"Layout/LineLength":{"Enabled":true,"Max":20},"Layout/SpaceInsideParens":{"Enabled":false,"EnforcedStyle":"space"}}}
a = begin
  éééééé if aaa
end
