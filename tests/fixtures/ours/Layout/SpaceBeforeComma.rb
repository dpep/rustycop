#---
foo(1 \
  , 2)
foo(<<~A , 1)
  b , c
A
foo(1 , 2)
a { |b , c| d }
a {|(b , c) , d| e }
a , b = 1 , 2
foo("a" , %w[a] , :"a" , `a`\
  , 1)
foo("
" , 1)
#---
foo(<<~A , <<~B , 2)
  b
A
  c
B
foo(<<~A, 1
  b
A
  )
#---
foo(:"a\
" ,"a\
" ,b)
