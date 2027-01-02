#--- {"why": "comments after it"}
describe A do
  context 'a' do
  end
  # rubocop:enable Foo/Bar
  # why
  context 'b' do
  end # note
  # rubocop:disable Foo/Bar
  context('c') { }
=begin
text
=end
  context('d') { }
  foo
  shared_examples('e') { <<~F }
    text
  F
  foo
  context('g') { _1 }
  foo; context('h') { }; foo
  é = context('i') { }
  foo
end
#--- {"why": "it needs a sequence around it"}
if a
  describe(B) { }
else
  describe(C) { }
end
foo do
  describe(D) { }
rescue E
  nil
end
begin
  describe(F) { }
  nil
end
#--- {"source": "describe A do\r\n  context('a') { }\r\n  foo\r\nend\r\ncontext('b') { }\r\n  \t\r\nfoo\r\n"}
#--- {"source": "describe(A) { }\nfoo\n__END__\n"}
