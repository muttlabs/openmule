import { expect, it } from "vitest";
import { myContact, parseContact } from "./contact";

const user_hash = "0123456789abcdef0123456789abcdef";

it("reads back the contact it writes", () => {
  const server = { client_id: 0xc8070201, high_id: true };
  const text = myContact({ user_hash, tcp_port: 4662, server });
  expect(text).toBe(`${user_hash} 1.2.7.200:4662`);
  expect(parseContact(text)).toEqual({ user: user_hash, address: "1.2.7.200:4662" });
  expect(myContact({ user_hash, tcp_port: 4662, server: { client_id: 5, high_id: false } })).toBe(user_hash);
  expect(parseContact(` ${user_hash.toUpperCase()} `)).toEqual({ user: user_hash, address: "" });
  expect(parseContact("bob 1.2.3.4:4662")).toBeNull();
});
