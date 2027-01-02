#---
describe ' a' do end
describe 'a ' do end
it 'a  b'
it "a\tb"
it "a \tb  c"
it "a\n  b"
it "a  \nb"
it "  "
it " "
it ""
it 'a  b' ' c'
it "a  #{b}"
it "#{b}  a"
it "#{'b'}  a"
it "#{:b}  a"
it "#{b(:c)}  a"
it "a #{b  +  c} d"
it "a #{b  +  c} d  e"
it "a#{b} "
it %q( a )
it %( a)
it ?\s
it 'é  è'
it "a\u00a0 b"
it "a\u3000"
it "a\\  b"
it <<~B
  a  b
B
it :a
it 'a', ' b'
RSpec.describe ' a'
::RSpec.describe ' a'
x.describe ' a'
RSpec&.describe ' a'
shared_examples ' a'
it ' é'
it "a  b
   c"
it 'a  b',
   c: 1 do end
context(' a') { }
context(' a', &b)
