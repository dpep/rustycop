# own
puts 1
p 2 # rubocop:disable Acme/NoPuts
puts 3 # rubocop:todo Acme
# rubocop:disable Acme/NoPuts
puts 4
# rubocop:enable Acme/NoPuts
puts 5
