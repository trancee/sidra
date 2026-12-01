'use strict'

function createReservations(catalogue) {
  const available = new Map(catalogue)
  const availableCopies = title => available.get(title) ?? 0

  return {
    availableCopies,
    reserve(title, quantity, note = '') {
      const stock = availableCopies(title)
      if (!Number.isSafeInteger(quantity) || quantity <= 0 || quantity > stock) {
        return { status: 'refused' }
      }

      available.set(title, stock - quantity)
      const copies = quantity === 1 ? 'copy' : 'copies'
      const heading = `Reserved ${quantity} ${copies} of ${title}.`
      return {
        status: 'confirmed',
        confirmation: note ? `${heading}\nPickup note:\n${note}` : heading,
      }
    },
  }
}

module.exports = { createReservations }
