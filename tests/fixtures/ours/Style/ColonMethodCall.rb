#---
é::b + a::b(1)
A::B(1)
Java::int
Java::é::b
::Java::c
a::b = 1
a::()
a { }::b
A::
  é
#--- {"why":"Only constants."}
A::B::É
::C
#--- {"why":"Nothing else with `::` and a small letter."}
A::É
é::É()
#---
A::É::_a
#---
A::(1)
