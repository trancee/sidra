'use strict'

const assert = require('node:assert/strict')
const { Given, When, Then } = require('@cucumber/cucumber')
const { createReservations } = require('./reservations.cjs')

Given('these books are available for pickup:', function (table) {
  const catalogue = table.hashes().map(({ title, copies }) => [title, Number(copies)])
  this.reservations = createReservations(catalogue)
})

When('a patron requests a quantity of {int} for {string}', function (quantity, title) {
  this.result = this.reservations.reserve(title, quantity)
})

When('a patron requests {int} copy/copies of {string} with this pickup note:', function (quantity, title, note) {
  this.result = this.reservations.reserve(title, quantity, note)
})

Then('the reservation is {word}', function (status) {
  assert.equal(this.result.status, status)
})

Then('the available quantity of {string} is {int}', function (title, quantity) {
  assert.equal(this.reservations.availableCopies(title), quantity)
})

Then('the pickup confirmation reads:', function (confirmation) {
  assert.equal(this.result.confirmation, confirmation)
})
