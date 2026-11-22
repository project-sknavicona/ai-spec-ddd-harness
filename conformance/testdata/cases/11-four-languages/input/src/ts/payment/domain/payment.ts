import { Gateway } from "@pay/infrastructure/gateway";
import type { Money } from './money';
const re = /import "x";/g;
const msg = `import ${"y"} from 'z'`;
export class Payment {}
export interface PaymentRepo {}
export type PaymentId = string;
export async function load(name: string) { return import(name); }
