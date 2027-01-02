#---
it do
  a = instance_double(B).as_null_object
  b = instance_double(B, c: 1)
    .as_null_object
  c = instance_double(B).as_null_object
  d = instance_double.as_null_object
  e = foo.instance_double(B).as_null_object
  f = instance_double(B)&.as_null_object
  g = instance_double(B).as_null_object(1)
  @h = instance_double(B).as_null_object
  i, j = instance_double(B).as_null_object
  k ||= instance_double(B).as_null_object
  l = instance_double(B) { }.as_null_object
  m = instance_double(B).as_null_object
  expect(a).to have_received(:x)
  foo { expect(b).to have_received(:x).with(1) }
  foo { expect(b).to have_received, 1 }
  expect(c).not_to have_received(:x)
  expect(d).to have_received
  expect(e).to have_received(:x)
  expect(f).to have_received(:x)
  expect(g).to have_received(:x)
  expect(@h).to have_received(:x)
  expect(k).to have_received(:x)
  expect(l).to have_received(:x)
  expect(m, 1).to have_received(:x)
end
before do
  a = instance_double(B).as_null_object
  expect(a).to have_received(:x)
end
it do
  it { a = instance_double(B).as_null_object }
  expect(a = 1).to b
  foo { |a| expect(a).to have_received(:x) }
end
