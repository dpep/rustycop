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
#--- {"config":{"EnforcedStyle":"empty_lines_except_namespace"}}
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
#--- {"config":{"EnforcedStyle":"empty_lines_special"}}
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
#--- {"config":{"EnforcedStyle":"beginning_only"}}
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
#--- {"config":{"EnforcedStyle":"ending_only"}}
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
#--- {"config":{"EnforcedStyle":"empty_lines_special"}}
class A
  def self.a; end
end
class A
  protected

  a
end
class A
  private if a
  b
end
class A
  private unless a
  b
end
class A
  private :a
  b
end
class A
  a.private
  b
end
class A
  private if a || b
  public
end
class A < B
  a

  def self.b; end

end
class A
  a if b
  def b; end
end
class A; end
class A
  end
class A; a
end
class A
  a; end
#--- {"config":{"EnforcedStyle":"empty_lines"}}
class A
  ..1
end
class A
end if false
class A; end
class A; a
end
class A
  a; end
class A
end
