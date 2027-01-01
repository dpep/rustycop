#---
foo do

  a

end
foo do |x|


  b


end
foo {

  c }
foo
  .bar do

  d

end
foo do

  # e

  f

  # g

end
foo(1,
    2) do

  h

end
def a

  1

end
def b(x,

      y)

  2

end
def c

end
def d

  # e
end
def self.e

  1
rescue

  2

else

  3

ensure

  4

end
class F < G

  a

end
class H

  def i
  end

end
class J <
    K

  b

end
class << self

  c

end
begin

  1

rescue A,
       B => e

  2

end
begin

end
begin
  1 end
def k() =

  1
def l; 1

end
def m

  a
    .b
    &.c
end
#--- {"config":{"EnforcedStyle":"empty_lines"}}
foo do
  a
end
foo do

  a
  b

end
foo do
  # a
  b
  # c
end
foo do
end
class A
  class B
    def c
    end
  end
end
class A

  # b

  # c
  def d; end
  e

end
class A
  b
  def c; end
end
class A
  # b
  def c; end
end
class A
  b

  def c; end
end
class A
  private

  def c; end
end
class A
  class B; end
  class C; end
end
class A
  b
  # c
  def d; end
end
class A
  class B
    c
  end
  # d
end
