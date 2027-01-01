#---
é = [ 1, 'é' ]
é = [ # é
  1 ]
é = [	1	]
é = [1, [ 2 ], %w[ a b ] ]
é = [ ]
é = [
]
é = [
  1 ]
é = [ 1,
      2
    ]
é = [<<~A, 1 ]
  é ]
A
é[ 1 ] = [a[ 1 ] ]
def é = [ 1]
#--- {"config":{"EnforcedStyle":"space","EnforcedStyleForEmptyBrackets":"space"}}
é = [1, 'é']
é = [# é
  1]
é = [1, [ 2 ], %w[ a b ] ]
é = []
é = [ ]
é = [  ]
é = [
]
é = [1,
     2
    ]
é = [
  1]
#--- {"config":{"EnforcedStyle":"compact"}}
é = [[ 'é' ], [ 2 ]]
é = [ [ 1 ], [ 2 ] ]
é = [
  [ 1 ],
  [ 2 ]
]
é = [[ 1 ],
     [ 2 ]
]
é = [1, [ 2 ]
]
é = [
  1, [ 2 ] ]
é = [1,
  2
]
é = [1, a[ 2 ] ]
é = [ # é
  [ 1 ]
]
é = [1
]
é = [ a {
  1
}
]
#--- {"config":{"EnforcedStyle":"compact"}, "others":{"Layout/MultilineArrayBraceLayout":{"Enabled":true,"EnforcedStyle":"new_line"}}}
é = [[ 1 ],
     [ 2 ]
]
é = [ 1,
      [ 2 ]
]
case é
in Foo[[ 1 ],
       [ 2 ]
]
  1
end
#--- {"ruby":"3.4", "why":"a pattern in a constant's brackets stands for all of it"}
case é
in [ a, [ b ] ]
  1
in Foo[ a, [ b ] ]
  1
in Foo([ 1, 'é' ], [ 3 ])
  1
in [ 1 ], [ 2 ]
  1
in [ ]
  1
in [ *, 1, * ]
  1
in [ a, ]
  1
in Foo[ ^([ 1 ]) ]
  1
end
#--- {"config":{"EnforcedStyleForEmptyBrackets":"no_space"}}
é = [  ]
é = []
é = [
]
é = [ # é
]
#--- {"config":{"EnforcedStyle":"space"}}
é = [1
]
é = ['é',
2
]
