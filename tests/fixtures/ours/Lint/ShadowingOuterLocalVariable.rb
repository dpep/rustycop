#---
foo = 1
bar { |foo| foo }
bar { |_foo| 1 }
bar { |x; foo| foo }
bar { |*foo| foo }
bar { |foo: 1| foo }
bar { |(a, foo)| foo }
-> (foo) { foo }
_x = 1
bar { |_x| 1 }
#---
# A ractor has no outer variables.
foo = 1
Ractor.new { |foo| foo }
::Ractor.new(foo) { |foo| foo }
Ractor.make { |foo| foo }
Other.new { |foo| foo }
ractor.new { |foo| foo }
#---
# Different branches of one condition.
if a
  foo = 1
else
  bar { |foo| foo }
end
#---
if a
  foo = 1
elsif b
  bar { |foo| foo }
else
  bar { |foo| foo }
end
#---
# The same branch, or one around the other.
if a
  foo = 1
  bar { |foo| foo }
end
#---
foo = 1
if a
  bar { |foo| foo }
end
#---
if a
  foo = 1
end
bar { |foo| foo }
#---
if a
  foo = 1
end
if b
  bar { |foo| foo }
end
#---
if a
  foo = 1
end
if b
  c
  bar { |foo| foo }
end
#---
case a
when 1 then foo = 1
when 2 then bar { |foo| foo }
end
#---
case a
when 1
  foo = 1
when 2
  b
  bar { |foo| foo }
end
#---
case a
when foo = 1
  b
else
  bar { |foo| foo }
end
#---
# Patterns.
case a
in { foo: }
  b
in { b: }
  bar { |foo| foo }
end
#---
case a
in { foo: }
  bar { |foo| foo }
end
#---
case a
in { foo: }
  b
end
case c
in { b: }
  bar { |foo| foo }
end
#---
# While, and a value that is the block itself.
while a
  foo = 1
  bar { |foo| foo }
end
foo = bar { |foo| foo }
x = bar { |x| bar { |x| x } }
#---
def a(foo)
  bar { |foo| foo }
  bar { |foo| foo } if foo
  foo ? bar { |foo| foo } : 1
end
#---
def a(foo = bar { |foo| foo })
  foo
end
#---
# The same code as in the other branch, but after the condition.
def a
  if b
    foo = 1
  else
    c(bar { |foo| foo })
  end
  c(bar { |foo| foo })
end
