#---
class A
  1
  rescue
  2
  ensure
  3
end
module B
  1
  rescue
  2
  ensure
  3
end
class C::D < E
  1
    rescue
    2
end
class << self
  1
  rescue
  2
end
a = foo rescue 1
begin
  foo rescue 1
    rescue
    foo rescue 2
    ensure
    3
end
x rescue begin
  1
  rescue
  2
  end
#---
foo
  .bar do
    1
  rescue
    2
  end
foo
  .bar do
    1
   rescue
    2
  end
foo.
  bar do
    1
  ensure
    2
  end
foo
  &.bar(1) do
    1
    rescue
    2
  end
super do
  1
  rescue
  2
end
x = foo.bar do
  1
    rescue
    2
end
foo.bar do
  1
    rescue
    2
end
