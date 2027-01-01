#---
if é
  # b
  if a || b # c
    # d
    c
  end
end
unless a && b
  unless c
    d
  end
end
unless a || b
  if not c
    d
  end
end
if a.b c, d
  e if a b do 1 end
end
if a
  c unless b.é 1
end
c if b if a
c unless b == 1 unless a
if a then if b then c end end
if a && b = c and d && (e = f)
  if g and h && i = 1
    j
  end
end
if a == 1
  if b c
    d
  end end
if a
  if b
    if c
      d
    end
  end
end
if a { 1 }
  if !b
    c
  end
end
if (a; b)
  if a[1]
    c
  end
end
if a ||= 1
  if b&.c 1
    d
  end
end
#--- {"why":"No such nesting."}
if é = a
  if é
    b
  end
end
if (@a = 1) && b
  if @a
    b
  end
end
if (a, b = c)
  if b
    1
  end
end
if a.b = 1
  if a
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
  if b
    c
  end
else
  d
end
if a
  b
elsif c
  if d
    e
  end
end
a ? (b if c) : d
a ? 1 : 2 if b
if a
end
if a
  (b if c)
end
#--- {"why":"It would not parse."}
a(if b
  if c; 1; end
end)
if a <<~A
  b
A
  if c
    d
  end
end
#--- {"config":{"AllowModifier":true}}
if é
  a if b
end
if a
  if b
    c
  end
end
if a
  b
end if c
#--- {"why":"Not a call, or one in a block."}
def c
  if yield é
    if super a
      b
    end
  end
end
if a
  if not b
    c
  end
end
if a
  if defined? b
    c
  end
end
if a
  if b c do |é| é end
    d
  end
end
