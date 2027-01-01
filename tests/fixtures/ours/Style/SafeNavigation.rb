#---
é.a if é
é.a(1) { |b| b } unless é.nil?
a.b unless !a
a.b unless a
a.b if !a.nil?
if é # c
  # d
  é.a
  # e
end
a ? a.b : nil
a ? nil : a.b
a.nil? ? nil : a.b.c
!a.nil? ? a.b : nil
!a ? nil : a.b
a.nil? ? b : nil
a.b&.c ? a&.b.c.d : nil
a&.b ? a.b.c : nil
a[0] ? a[0].b : nil
a ? a[0] : nil
a ? a.b[0] : nil
a ? a + 1 : nil
a ? a.b + 1 : nil
a ? a::b : nil
a ? !a.b : nil
a.b = 1 if a
a.b.nil? if a
a.b.c.d if a
a.b.c if a
a.empty? if a
(a.b) if a
return a.b if a
a.b if b
a.b(1) ? a.b(2).c : nil
x(a && a.b)
if a
  a.b
else
  nil
end
a.nil? if a
a.blank? if a
a.b.blank? if a
#---
é && é.a
a && (a.b)
(a) && a.b
a && ((a.b))
a && a.b && a.b.c
a and a.b && c
a and b && b.c and d && d.e
a && # é
  a.b
a && a.b || c
a && (b || a.c)
b && a && a.c.d && e
b && (a && a.c)
a && a.b(c && c.d)
a { b && b.c && b.c.d }
a { |b| c && (b && b.c && d) }
a.b(c).d && a.b(c).d.e
!a.nil? && a.b
!(a && a.b)
a && !a.b
a && a.b > 1
a && a.b.nil?
a && a::b
a.b && a&.b.c
a && a.b { 1 }
a && a.b { 1 }.c.d
foo(a) && a.b
a.(b && b.c)
#--- {"config":{"ConvertCodeThatCanStartToReturnNil":true,"MaxChainLength":1,"AllowedMethods":["é"]}}
!a.nil? && a.b
!a.nil? && a.b.c
a && a.b.é
a && a.é
!a.b.nil? && a.b.c && d
!nil? && a.b
#--- {"others":{"Lint/SafeNavigationChain":{"Enabled":false}}}
a && a.b
a && a.b.c
a.b if a
a.b.c if a
#--- {"why":"What is done with the result."}
é(a && a.b.c)
a(b && b.c.d) + 1
(a && a.b.c) + 1
a[b && b.c]
b.c.d if !!b
#--- {"config":{"ConvertCodeThatCanStartToReturnNil":true}}
!!a && a.b
!a && a.b
!(a.nil?) && a.b
#--- {"ruby":"3.4"}
a && é { _1 && _1.b && _1.b.c }
a && é { it && it.b && it.b.c }
a && é { |b| b && b.c && b.c.d }
#--- {"why":"An `or` at the end, which is not corrected."}
a && a.é and c || d
a && a.é && (c || d)
a && a.é && (c || d; e)
#--- {"why":"Calls that only look alike."}
é&.b ? c.b.d : nil
a&.b(1, 2) ? a.b(1).c : nil
a&.b(1) ? a.b(1, 2).c : nil
a ? a.b.! : nil
a && a.b.!
a ? a.! : nil
a && a.b.+(1)
a.b.+(1).c if a
a && (a.b; c)
