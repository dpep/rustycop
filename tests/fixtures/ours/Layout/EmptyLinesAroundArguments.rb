#---
foo(

  1,

  2

)
foo(<<~A,
  a

A

  1)
foo(<<~A, <<~B)

  a
A

B
foo 1,

  2
foo(a {

  1 },

  2)
foo('a

b',

  "c

d"

)
foo(-> {

  1 }

)
foo(->(a) do

  1
end,

  # b

  2)
a.(

  1)
a
  .b(1

  )
a[

  1

]
super(

  1
)
foo(

)
foo(1, [

  2

], {

  a: 1

})
foo(%w[

  a

  b
], (

  1

))
foo(

  &b)
foo(1) {

}
foo("

#{1}

", "#{


  2}"

  )
x.foo = 1,

  2
foo(a: 1,

    b: 2, **c

   )
foo(

  <<~A

    a

  A

)
foo <<~A, {

  a
A

  b: 1 }
#---
foo(

  # a
  1,

  # b

  2,
  # c

  3

  # d
)
foo(1, <<~A

  a
A

)
foo[1, <<~A

  a
A

]
foo(->(a) {

}, a { |b|

  1 }, (a;

  2))
