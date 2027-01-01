#---
a = 'b' +
  'c'
a = "b" \
  'c' +
  "d"
a = "b" <<
  "c"
a = 'b' + # c
  'd'
a = 'b' +
  # c
  'd'
a = 'b' +
  'c'.d
a = 'b' +
  'c' % 1
a = 'b' +
  'c' * 1
a = 'b' +
  'c'[0]
a = 'b' +
  'c' + d
a = 'b' +
  %(c)
a = %(b) +
  'c'
a = 'b' +
  c
a = b +
  'c'
a = "b#{1}" +
  "c#{2}"
a = 'b' +
  "c#{2}".d
a = 'b'.c +
  'd'
a = 'b' + 'c' +
  'd'
a = 'b' +
  'c' 'd'
a = 'b' -
  'c'
a = 'b' \
  'c'
a = 'b' + \
  'c'
a = 'b' +

  'c'
a = "b
c" +
  'd'
a = 'b' +
  'c
  d'
a = ?b +
  'c'
a = 'b' +
  ?c
a = :'b' +
  'c'
a = 'b' +
  :'c'
a = `b` +
  'c'
a = 'b' +
  `c`
a = '' +
  ''
a = 'b' +
  ''.d
a = <<~B +
  c
B
  'd'
a = { 'b' +
  'c' => 1, 'd': 1 }
foo('b' +
  'c')
foo['b' +
  'c']
a = 'b' +
  'c'&.d
a = 'b' +
  'c'
  .d
a = 'b' +
  'c' <<
  'd' +
  e
#--- {"source":"'a' +\n  'b'"}
#--- {"source":"'a' +\n  'b'.c"}
#---
a = ["b", <<~B].c + 'd' +
  x "e"
B
  'f'
a = "#{<<~B}c" +
  x "y #{"z"}"
B
  'd'
a = 'b' + # x
  "c#{"d" +
  'e'}"
a = 'b' + %w[a].b + 'c' +
  'd'
#--- {"why":"The text of a heredoc comes after its opening for the parser, wherever that is."}
a = ["b", <<~B, <<~C].d + 'e' +
  b "c"
  #{<<~D}
    d
  D
B
  c
C
  'f'
a = [<<~B, 'c' +
  b #{"c" * 2}
B
  'd']
a = 'b' +
  "c#{<<~D}" * 2
    d
  D
a = 'b' +
  "c#{<<~D}"
    d #{"e"}
  D
#--- {"source":"\"#{}\\\n\"+\n\"top\""}
#--- {"source": "\"#{<<~A}\" +\n#{<<~B}\nB\nA\n\"b\"\n"}
#--- {"source": "[<<~A, 'b' +\na\\\n#{c}\nA\n'd']\n"}
