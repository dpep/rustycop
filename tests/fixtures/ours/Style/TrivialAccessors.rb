#---
class A
  def é = @é
  def a?; @a; end
  def b; @c; end
  def d(e); @d = e; end
  def d=(e); @d = e; end
  def e=(f); @e = 1; end
  def g=(h = 1); @g = h; end
  def i=(j, k); @i = j; end
  def initialize; @initialize; end
  def to_s; @to_s; end
  private def l; @l; end
  memo(def m(); @m; end)
  def self.n; @n; end
    é; def self.o=(v) @o = v end
  def p.q; @q; end
  def r=; @r; end
  def s!; @s; end
  def t(u); @t; end
  def v; @@v; end
  a&.b(def w; @w; end)
end
#---
def a; @a; end
#---
def a; @a; end
b.instance_eval { def c; @c; end }
b.class_eval { def d; @d; end }
module M
  def e; @e; end
  b { def f; @f; end }
  class << self; def g; @g; end; end
end
#--- {"config":{"ExactNameMatch":false,"AllowPredicates":false,"AllowDSLWriters":false}}
class A
  def é?; @é; end
  def b; @c; end
  def d(e); @d = e; end
  def d=(e); @f = e; end
  def to_s; @to_s; end
end
#--- {"config":{"IgnoreClassMethods":true}}
class A
  def self.a; @a; end
  def b; @b; end
end
