#!/usr/bin/env ruby
# frozen_string_literal: true
# encoding: utf-8

# about é
é = ["a", 'b', "", '', "é漢", 'it''s', "a\tb", "two
lines", 'two
lines', "goes \
on", "goes \
on
and on", "x#{y}z", "#$a b#@c", ?a, ?\n, %(a b), %q(a 'b'
c\
d), %Q(a
\
b #{c}), "a\\
b"] # after é
w = [%w[a b], %w[ a  b
  c ], %i[a b], %W[a#{b} c\
d], %I[x y], %w[a\ b
c d\
e], %w[], %w[
  a
], %w[a\ b\ c\
d
]]
s = [:a, :"a b", :"a#{b}", :if, :[]=, :!, :!@, :~@, :+, :a=, :@a, :A, :"", %s(a b), :-@]
h = { a: 1, "b": 2, "c d": "e", :f => 3, 'g' => 4, "#{h}": 5, **i }
r = [/a/, /a#{b}c/mi, %r{a/b}x, /\//, /a
b/x, `ls`, %x(ls #{a}), "b"]
"#{{ "a": "b
c" }} d
e"
