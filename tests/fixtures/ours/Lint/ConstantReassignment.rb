#---
class A::B
  C = 1
end
::A::B::C = 1
A::B::C = [D = 1].freeze
module ::A
  B::C = 2
  remove_const 'D'
end
D = 2
#---
A, B = 1, 2
self::A = 1
x::B = 1
B = 2 if x
foo do
  B = 2
end
class A::B::C
  foo { A = 1 }
  A = 1
  self.remove_const(:A)
  A = 1
  x.remove_const :A
  A = 1
end
#---
module A
  class B
    C = 1
    D = 1
  end
end
::A::B::C = 2
::A::
  B::D = 2
::A::
  B::D = 3
#---
A = 1
::A = 2
:: A = 3
